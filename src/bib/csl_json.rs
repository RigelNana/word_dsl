use serde_json::Value;

use super::{BibDate, BibEntry, BibEntryKind, BibLoadError, BibPerson};

/// Parses CSL-JSON arrays (or single CSL-JSON item objects) into canonical [`BibEntry`] records.
pub(crate) struct CslJsonParser;

impl CslJsonParser {
    pub(crate) fn parse(source_path: &str, input: &str) -> Result<Vec<BibEntry>, BibLoadError> {
        let trimmed = input.trim_start_matches('\u{FEFF}');
        let root: Value = serde_json::from_str(trimmed).map_err(|err| BibLoadError::Parse {
            source_path: source_path.to_owned(),
            line: u32::try_from(err.line()).unwrap_or(1),
            column: u32::try_from(err.column()).unwrap_or(1),
            message: err.to_string(),
        })?;

        let items = match root {
            Value::Array(items) => items,
            Value::Object(_) => vec![root],
            _ => {
                return Err(BibLoadError::Parse {
                    source_path: source_path.to_owned(),
                    line: 1,
                    column: 1,
                    message: "CSL-JSON bibliography must be a JSON array or item object".to_owned(),
                });
            }
        };

        let mut entries = Vec::with_capacity(items.len());
        for (index, item) in items.into_iter().enumerate() {
            let Some(map) = item.as_object() else {
                return Err(BibLoadError::Parse {
                    source_path: source_path.to_owned(),
                    line: 1,
                    column: 1,
                    message: format!("CSL-JSON item #{index} must be a JSON object"),
                });
            };
            let Some(key) = Self::value_to_string(map.get("id")).filter(|s| !s.is_empty()) else {
                return Err(BibLoadError::Parse {
                    source_path: source_path.to_owned(),
                    line: 1,
                    column: 1,
                    message: format!("CSL-JSON item #{index} is missing a non-empty `id` field"),
                });
            };
            let (source_line, source_byte_start, source_byte_end) =
                Self::locate_id_in_source(input, &key);
            let kind = Self::value_to_string(map.get("type"))
                .as_deref()
                .map_or(BibEntryKind::Misc, BibEntryKind::from_csl);
            let title = Self::value_to_string(map.get("title")).unwrap_or_default();
            let authors = Self::parse_people(map.get("author"));
            let editors = Self::parse_people(map.get("editor"));
            let container_title = Self::value_to_string(map.get("container-title"));
            let publisher = Self::value_to_string(map.get("publisher"));
            let address = Self::value_to_string(map.get("publisher-place"))
                .or_else(|| Self::value_to_string(map.get("event-place")));
            let school = Self::value_to_string(map.get("publisher"))
                .filter(|_| matches!(kind, BibEntryKind::PhdThesis | BibEntryKind::MastersThesis));
            let edition = Self::value_to_string(map.get("edition"));
            let volume = Self::value_to_string(map.get("volume"));
            let number = Self::value_to_string(map.get("issue"))
                .or_else(|| Self::value_to_string(map.get("number")));
            let pages = Self::value_to_string(map.get("page"))
                .map(|p| p.replace("--", "-").replace('–', "-"));
            let date = map.get("issued").and_then(Self::parse_date);
            let accessed = map.get("accessed").and_then(Self::parse_date);
            let doi = Self::value_to_string(map.get("DOI"))
                .or_else(|| Self::value_to_string(map.get("doi")));
            let url = Self::value_to_string(map.get("URL"))
                .or_else(|| Self::value_to_string(map.get("url")));
            let note = Self::value_to_string(map.get("note"));

            entries.push(BibEntry {
                key,
                kind,
                title,
                authors,
                editors,
                container_title,
                publisher,
                address,
                school,
                edition,
                volume,
                number,
                pages,
                date,
                accessed,
                doi,
                url,
                note,
                source_path: source_path.to_owned(),
                source_line,
                source_byte_start,
                source_byte_end,
            });
        }
        Ok(entries)
    }

    fn value_to_string(value: Option<&Value>) -> Option<String> {
        match value? {
            Value::String(text) => {
                let trimmed = text.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            }
            Value::Number(num) => Some(num.to_string()),
            _ => None,
        }
    }

    fn parse_people(value: Option<&Value>) -> Vec<BibPerson> {
        let Some(Value::Array(list)) = value else {
            return Vec::new();
        };
        let mut people = Vec::new();
        for item in list {
            let Some(obj) = item.as_object() else {
                continue;
            };
            if let Some(literal) = Self::value_to_string(obj.get("literal")) {
                people.push(BibPerson::literal(literal));
                continue;
            }
            let family = Self::value_to_string(obj.get("family")).unwrap_or_default();
            let given = Self::value_to_string(obj.get("given")).unwrap_or_default();
            if family.is_empty() && given.is_empty() {
                continue;
            }
            if given.is_empty() && BibPerson::is_cjk_str(&family) {
                people.push(BibPerson::literal(family));
            } else {
                people.push(BibPerson::new(family, given));
            }
        }
        people
    }

    fn parse_date(value: &Value) -> Option<BibDate> {
        let obj = value.as_object()?;
        if let Some(Value::Array(outer)) = obj.get("date-parts")
            && let Some(Value::Array(first)) = outer.first()
        {
            let year = first.first().and_then(Self::json_to_i32);
            let month = first
                .get(1)
                .and_then(Self::json_to_i32)
                .and_then(|v| u8::try_from(v).ok());
            let day = first
                .get(2)
                .and_then(Self::json_to_i32)
                .and_then(|v| u8::try_from(v).ok());
            if year.is_some() {
                return Some(BibDate {
                    year,
                    month,
                    day,
                    raw: None,
                });
            }
        }
        let raw = Self::value_to_string(obj.get("raw"))
            .or_else(|| Self::value_to_string(obj.get("literal")))?;
        let year = raw
            .split(['-', '/', ' '])
            .next()
            .and_then(|tok| tok.parse::<i32>().ok());
        Some(BibDate {
            year,
            month: None,
            day: None,
            raw: Some(raw),
        })
    }

    fn json_to_i32(value: &Value) -> Option<i32> {
        match value {
            Value::Number(num) => num.as_i64().and_then(|v| i32::try_from(v).ok()),
            Value::String(text) => text.trim().parse::<i32>().ok(),
            _ => None,
        }
    }

    /// Finds the approximate line and byte span of `"id": "<key>"` in raw JSON for LSP navigation.
    fn locate_id_in_source(input: &str, key: &str) -> (u32, u32, u32) {
        let quoted_key = format!("\"{key}\"");
        let mut search_from = 0;
        while let Some(rel) = input[search_from..].find("\"id\"") {
            let id_pos = search_from + rel;
            let after_id = &input[id_pos + 4..];
            let trimmed = after_id.trim_start();
            if let Some(after_colon) = trimmed.strip_prefix(':') {
                let after_ws = after_colon.trim_start();
                if after_ws.starts_with(&quoted_key) {
                    let key_offset = input.len() - after_ws.len() + 1; // byte after opening quote
                    let line = u32::try_from(
                        input[..key_offset].bytes().filter(|&b| b == b'\n').count() + 1,
                    )
                    .unwrap_or(1);
                    let start = u32::try_from(key_offset).unwrap_or(u32::MAX);
                    let end = u32::try_from(key_offset + key.len()).unwrap_or(u32::MAX);
                    return (line, start, end);
                }
            }
            search_from = id_pos + 4;
        }
        (1, 0, 0)
    }
}
