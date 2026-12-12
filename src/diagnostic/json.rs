use serde_json::{Value, json};

use crate::source::{LineColumn, SourceFile, Utf16Position};

use super::Diagnostic;

/// Schema version for machine-readable JSON diagnostic output.
pub const DIAGNOSTIC_JSON_SCHEMA_VERSION: u32 = 1;

/// Machine-readable diagnostic report backed by the shared compiler [`Diagnostic`] model.
pub struct DiagnosticReport<'a> {
    file: Option<&'a str>,
    output: Option<&'a str>,
    source: &'a str,
    module_sources: Vec<(&'a str, &'a str)>,
    diagnostics: &'a [Diagnostic],
}

impl<'a> DiagnosticReport<'a> {
    /// Creates a diagnostic report for a source buffer and its diagnostics.
    pub const fn new(
        file: Option<&'a str>,
        source: &'a str,
        diagnostics: &'a [Diagnostic],
    ) -> Self {
        Self {
            file,
            output: None,
            source,
            module_sources: Vec::new(),
            diagnostics,
        }
    }

    /// Attaches an emitted output path (used for successful `build --format json`).
    pub const fn with_output(mut self, output: &'a str) -> Self {
        self.output = Some(output);
        self
    }

    /// Attaches loaded module sources `(normalized_path, source_text)` so cross-file diagnostics
    /// resolve accurate line, column, and UTF-16 ranges against their originating file.
    pub fn with_module_sources(mut self, sources: Vec<(&'a str, &'a str)>) -> Self {
        self.module_sources = sources;
        self
    }

    /// Converts this report to a stable JSON object value.
    pub fn to_json_value(&self) -> Value {
        let root_source = SourceFile::new(self.source);
        let items: Vec<Value> = self
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let (diag_file, source_file) = if let Some(module_file) = diagnostic.file() {
                    let module_source = self
                        .module_sources
                        .iter()
                        .find(|(path, _)| *path == module_file)
                        .and_then(|(_, text)| SourceFile::new(text));
                    (Some(module_file), module_source)
                } else {
                    (self.file, root_source)
                };
                Self::diagnostic_value(diagnostic, diag_file, source_file)
            })
            .collect();
        let ok = self.diagnostics.is_empty();
        let mut map = serde_json::Map::new();
        map.insert(
            "schema_version".to_owned(),
            Value::from(DIAGNOSTIC_JSON_SCHEMA_VERSION),
        );
        map.insert("ok".to_owned(), Value::from(ok));
        if let Some(file) = self.file {
            map.insert("file".to_owned(), Value::from(file));
        }
        if let Some(output) = self.output {
            map.insert("output".to_owned(), Value::from(output));
        }
        map.insert("diagnostics".to_owned(), Value::Array(items));
        Value::Object(map)
    }

    /// Serializes this report as compact JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.to_json_value())
            .expect("JSON diagnostic report serialization is infallible")
    }

    /// Serializes this report as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(&self.to_json_value())
            .expect("JSON diagnostic report serialization is infallible")
    }

    fn diagnostic_value(
        diagnostic: &Diagnostic,
        file: Option<&str>,
        source_file: Option<SourceFile<'_>>,
    ) -> Value {
        let span = diagnostic.primary_span();
        let (start_byte, end_byte, start_lc, end_lc, start_u16, end_u16) =
            if let Some(source) = source_file {
                let len = source.len();
                let start = span.start().min(len);
                let end = span.end().clamp(start, len);
                let start_lc = source.line_column(start);
                let end_lc = source.line_column(end);
                let start_u16 = source.utf16_position(start);
                let end_u16 = source.utf16_position(end);
                (start, end, start_lc, end_lc, start_u16, end_u16)
            } else {
                (span.start(), span.end(), None, None, None, None)
            };

        let mut span_obj = serde_json::Map::new();
        span_obj.insert("start_byte".to_owned(), Value::from(start_byte));
        span_obj.insert("end_byte".to_owned(), Value::from(end_byte));
        if let Some(lc) = start_lc {
            Self::insert_line_column(&mut span_obj, "start_line", "start_column", lc);
        }
        if let Some(lc) = end_lc {
            Self::insert_line_column(&mut span_obj, "end_line", "end_column", lc);
        }
        if let Some(u16_pos) = start_u16 {
            span_obj.insert("start_utf16".to_owned(), Self::utf16_value(u16_pos));
        }
        if let Some(u16_pos) = end_u16 {
            span_obj.insert("end_utf16".to_owned(), Self::utf16_value(u16_pos));
        }

        let mut item = serde_json::Map::new();
        item.insert("code".to_owned(), Value::from(diagnostic.code().as_str()));
        item.insert("severity".to_owned(), Value::from("error"));
        item.insert("message".to_owned(), Value::from(diagnostic.message()));
        if let Some(file) = file {
            item.insert("file".to_owned(), Value::from(file));
        }
        item.insert("span".to_owned(), Value::Object(span_obj));
        Value::Object(item)
    }

    fn insert_line_column(
        map: &mut serde_json::Map<String, Value>,
        line_key: &str,
        column_key: &str,
        lc: LineColumn,
    ) {
        map.insert(line_key.to_owned(), Value::from(lc.line()));
        map.insert(column_key.to_owned(), Value::from(lc.column()));
    }

    fn utf16_value(pos: Utf16Position) -> Value {
        json!({
            "line": pos.line(),
            "character": pos.character(),
        })
    }
}
