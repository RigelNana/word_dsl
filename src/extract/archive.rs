use std::collections::BTreeMap;
use std::io::{Read, Seek};

use zip::ZipArchive;

use super::ExtractError;

/// Read-only view over an OOXML `.docx` ZIP package for template extraction.
pub(super) struct DocxArchive {
    parts: BTreeMap<String, Vec<u8>>,
}

impl DocxArchive {
    /// Loads the OOXML XML parts needed for skeleton extraction from a seekable reader.
    pub(super) fn from_reader<R: Read + Seek>(reader: R) -> Result<Self, ExtractError> {
        let mut archive = ZipArchive::new(reader).map_err(ExtractError::InvalidArchive)?;
        let mut parts = BTreeMap::new();

        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(ExtractError::InvalidArchive)?;
            if entry.is_dir() {
                continue;
            }
            let normalized = Self::normalize_path(entry.name());
            if !Self::is_relevant_part(&normalized) {
                continue;
            }
            let mut bytes = Vec::with_capacity(entry.size().min(4 * 1024 * 1024) as usize);
            entry
                .read_to_end(&mut bytes)
                .map_err(|source| ExtractError::PartRead {
                    part: normalized.clone(),
                    source,
                })?;
            parts.insert(normalized, bytes);
        }

        if !parts.contains_key("word/document.xml") {
            return Err(ExtractError::MissingPart("word/document.xml"));
        }

        Ok(Self { parts })
    }

    pub(super) fn part_utf8(&self, path: &str) -> Result<Option<&str>, ExtractError> {
        let Some(bytes) = self.parts.get(path) else {
            return Ok(None);
        };
        let text = std::str::from_utf8(bytes).map_err(|source| ExtractError::InvalidUtf8 {
            part: path.to_owned(),
            source,
        })?;
        Ok(Some(text))
    }

    pub(super) fn required_part_utf8(&self, path: &'static str) -> Result<&str, ExtractError> {
        self.part_utf8(path)?.ok_or(ExtractError::MissingPart(path))
    }

    pub(super) fn resolve_word_target(target: &str) -> String {
        let trimmed = target.trim().replace('\\', "/");
        if let Some(abs) = trimmed.strip_prefix('/') {
            return Self::normalize_path(abs);
        }
        let mut segments: Vec<&str> = vec!["word"];
        for segment in trimmed.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop();
                }
                other => segments.push(other),
            }
        }
        segments.join("/")
    }

    fn normalize_path(name: &str) -> String {
        name.trim_start_matches('/').replace('\\', "/")
    }

    fn is_relevant_part(path: &str) -> bool {
        if matches!(
            path,
            "docProps/core.xml"
                | "word/document.xml"
                | "word/styles.xml"
                | "word/settings.xml"
                | "word/numbering.xml"
                | "word/_rels/document.xml.rels"
        ) {
            return true;
        }
        if path.starts_with("word/theme/") && path.ends_with(".xml") {
            return true;
        }
        if path.starts_with("word/header") && path.ends_with(".xml") {
            return true;
        }
        if path.starts_with("word/footer") && path.ends_with(".xml") {
            return true;
        }
        false
    }
}
