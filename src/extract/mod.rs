mod archive;
mod model;
mod render;
mod xml;

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use archive::DocxArchive;
use model::DocxParser;
use render::ScaffoldRenderer;

use crate::Formatter;

/// Configuration options controlling `.docx` skeleton extraction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExtractOptions {
    /// Emit only the preamble (`--- ... ---`) without a `@document` skeleton.
    pub template_only: bool,
    /// Include unused custom styles from `word/styles.xml` as well as used styles.
    pub all_styles: bool,
    /// Preserve every section verbatim without collapsing consecutive identical layouts.
    pub all_sections: bool,
    /// Always emit numeric `pt` font sizes instead of Chinese type size names (`.小四`, `.五号`, ...).
    pub no_chinese_sizes: bool,
}

/// Summary statistics produced by [`Extractor`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExtractStats {
    pub has_metadata: bool,
    pub has_settings: bool,
    pub page_presets: usize,
    pub doc_grid_presets: usize,
    pub builtin_styles: usize,
    pub custom_paragraph_styles: usize,
    pub custom_character_styles: usize,
    pub omitted_unused_styles: usize,
    pub sections: usize,
    pub original_sections: usize,
    pub header_footer_regions: usize,
}

/// A structured, non-fatal note describing an explicit extraction decision (such as
/// omitting unused styles, collapsing identical sections, or skipping an unsupported border).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractNote {
    category: &'static str,
    message: String,
}

impl ExtractNote {
    pub(super) fn new(category: &'static str, message: String) -> Self {
        Self { category, message }
    }

    pub fn category(&self) -> &'static str {
        self.category
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The canonically formatted Word DSL scaffold produced from an existing `.docx` template.
#[derive(Clone, Debug)]
pub struct ExtractOutcome {
    source: String,
    stats: ExtractStats,
    notes: Vec<ExtractNote>,
}

impl ExtractOutcome {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn stats(&self) -> &ExtractStats {
        &self.stats
    }

    pub fn notes(&self) -> &[ExtractNote] {
        &self.notes
    }
}

/// Errors returned while reading or extracting a `.docx` package.
#[derive(Debug)]
pub enum ExtractError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    InvalidArchive(zip::result::ZipError),
    MissingPart(&'static str),
    PartRead {
        part: String,
        source: io::Error,
    },
    InvalidUtf8 {
        part: String,
        source: std::str::Utf8Error,
    },
    MalformedXml {
        part: String,
        detail: String,
    },
}

impl fmt::Display for ExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "failed to open `{}`: {source}", path.display())
            }
            Self::InvalidArchive(err) => write!(f, "invalid `.docx` ZIP archive: {err}"),
            Self::MissingPart(part) => write!(f, "missing required OOXML part `{part}`"),
            Self::PartRead { part, source } => {
                write!(f, "failed to read OOXML part `{part}`: {source}")
            }
            Self::InvalidUtf8 { part, source } => {
                write!(f, "OOXML part `{part}` is not valid UTF-8: {source}")
            }
            Self::MalformedXml { part, detail } => {
                write!(f, "malformed XML in `{part}`: {detail}")
            }
        }
    }
}

impl Error for ExtractError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::PartRead { source, .. } => Some(source),
            Self::InvalidArchive(err) => Some(err),
            Self::InvalidUtf8 { source, .. } => Some(source),
            Self::MissingPart(_) | Self::MalformedXml { .. } => None,
        }
    }
}

/// Reverse-extracts a clean, compilable Word DSL template skeleton from an existing `.docx` file.
pub struct Extractor {
    options: ExtractOptions,
}

impl Extractor {
    pub fn new(options: ExtractOptions) -> Self {
        Self { options }
    }

    /// Extracts a `.docx` template from a file path on disk.
    ///
    /// # Errors
    /// Returns [`ExtractError`] if the file cannot be opened, is not a valid `.docx` archive,
    /// is missing `word/document.xml`, or contains malformed XML.
    pub fn extract_path(&self, path: &Path) -> Result<ExtractOutcome, ExtractError> {
        let file = File::open(path).map_err(|source| ExtractError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let label = path.file_name().map(|n| n.to_string_lossy().into_owned());
        self.extract_reader(file, label.as_deref())
    }

    /// Extracts a `.docx` template from an in-memory byte slice.
    ///
    /// # Errors
    /// Returns [`ExtractError`] if `bytes` is not a valid `.docx` archive or contains malformed XML.
    pub fn extract_bytes(&self, bytes: &[u8]) -> Result<ExtractOutcome, ExtractError> {
        self.extract_reader(Cursor::new(bytes), None)
    }

    /// Extracts a `.docx` template from any seekable reader.
    ///
    /// # Errors
    /// Returns [`ExtractError`] if the stream cannot be parsed as a `.docx` package.
    pub fn extract_reader<R: Read + Seek>(
        &self,
        reader: R,
        source_label: Option<&str>,
    ) -> Result<ExtractOutcome, ExtractError> {
        let archive = DocxArchive::from_reader(reader)?;
        let (template, notes) = DocxParser::new(&archive, self.options).parse()?;
        let (raw_source, stats) =
            ScaffoldRenderer::new(&template, self.options, source_label).render();
        let formatted = Formatter::new().format(&raw_source);
        Ok(ExtractOutcome {
            source: formatted,
            stats,
            notes,
        })
    }
}
