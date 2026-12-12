use indexmap::IndexMap;

use super::{BibDate, BibEntry, BibEntryKind, BibLoadError, BibPerson};

/// Pure-Rust recursive-descent BibTeX parser with line/column diagnostics and LaTeX escape decoding.
pub(crate) struct BibtexParser<'a> {
    source_path: &'a str,
    input: &'a str,
    pos: usize,
    line: u32,
    column: u32,
    macros: IndexMap<String, String>,
}

impl<'a> BibtexParser<'a> {
    pub(crate) fn parse(
        source_path: &'a str,
        input: &'a str,
    ) -> Result<Vec<BibEntry>, BibLoadError> {
        let mut parser = Self::new(source_path, input);
        parser.parse_all()
    }

    fn new(source_path: &'a str, input: &'a str) -> Self {
        let mut macros = IndexMap::new();
        for (key, value) in [
            ("jan", "January"),
            ("feb", "February"),
            ("mar", "March"),
            ("apr", "April"),
            ("may", "May"),
            ("jun", "June"),
            ("jul", "July"),
            ("aug", "August"),
            ("sep", "September"),
            ("oct", "October"),
            ("nov", "November"),
            ("dec", "December"),
        ] {
            macros.insert(key.to_owned(), value.to_owned());
        }
        let mut parser = Self {
            source_path,
            input,
            pos: 0,
            line: 1,
            column: 1,
            macros,
        };
        if parser.input.starts_with('\u{FEFF}') {
            parser.advance_char();
        }
        parser
    }

    fn parse_all(&mut self) -> Result<Vec<BibEntry>, BibLoadError> {
        let mut entries = Vec::new();
        while !self.is_eof() {
            if !self.skip_to_next_at() {
                break;
            }
            // Consume '@'
            self.advance_char();
            self.skip_ws_and_comments();
            let entry_type = self.read_identifier();
            if entry_type.is_empty() {
                return Err(self.error("expected BibTeX entry type after `@`"));
            }
            let lower_type = entry_type.to_ascii_lowercase();
            self.skip_ws_and_comments();
            let close_delim = match self.peek_char() {
                Some('{') => {
                    self.advance_char();
                    '}'
                }
                Some('(') => {
                    self.advance_char();
                    ')'
                }
                _ => {
                    if lower_type == "comment" {
                        // Line-style `@comment ...` without delimiter
                        while let Some(ch) = self.peek_char() {
                            self.advance_char();
                            if ch == '\n' {
                                break;
                            }
                        }
                        continue;
                    }
                    return Err(self.error(&format!("expected `{{` or `(` after `@{entry_type}`")));
                }
            };

            match lower_type.as_str() {
                "comment" => {
                    self.skip_balanced_body(close_delim)?;
                }
                "preamble" => {
                    self.skip_balanced_body(close_delim)?;
                }
                "string" => {
                    self.parse_string_macro(close_delim)?;
                }
                _ => {
                    let entry = self.parse_entry(&lower_type, close_delim)?;
                    entries.push(entry);
                }
            }
        }
        Ok(entries)
    }

    fn skip_to_next_at(&mut self) -> bool {
        while let Some(ch) = self.peek_char() {
            if ch == '%' {
                while let Some(c) = self.peek_char() {
                    self.advance_char();
                    if c == '\n' {
                        break;
                    }
                }
                continue;
            }
            if ch == '@' {
                return true;
            }
            self.advance_char();
        }
        false
    }

    fn skip_balanced_body(&mut self, close_delim: char) -> Result<(), BibLoadError> {
        let mut depth = 1_u32;
        while let Some(ch) = self.peek_char() {
            self.advance_char();
            if ch == '{' {
                depth += 1;
            } else if ch == '}' && close_delim == '}' {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            } else if ch == ')' && close_delim == ')' && depth == 1 {
                return Ok(());
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
            }
        }
        Err(self.error(&format!(
            "unterminated entry body, expected `{close_delim}`"
        )))
    }

    fn parse_string_macro(&mut self, close_delim: char) -> Result<(), BibLoadError> {
        self.skip_ws_and_comments();
        let name = self.read_identifier().to_ascii_lowercase();
        if name.is_empty() {
            return Err(self.error("expected macro name in `@string`"));
        }
        self.skip_ws_and_comments();
        if self.peek_char() != Some('=') {
            return Err(self.error("expected `=` in `@string` definition"));
        }
        self.advance_char();
        let value = self.parse_field_value()?;
        self.skip_ws_and_comments();
        if self.peek_char() != Some(close_delim) {
            return Err(self.error(&format!("expected `{close_delim}` to close `@string`")));
        }
        self.advance_char();
        self.macros.insert(name, value);
        Ok(())
    }

    fn parse_entry(
        &mut self,
        entry_type: &str,
        close_delim: char,
    ) -> Result<BibEntry, BibLoadError> {
        self.skip_ws_and_comments();
        let key_line = self.line;
        let key_start = self.pos;
        let key = self.read_citation_key();
        let key_end = self.pos;
        if key.is_empty() {
            return Err(self.error(&format!("expected citation key in `@{entry_type}`")));
        }
        self.skip_ws_and_comments();
        if self.peek_char() == Some(',') {
            self.advance_char();
        } else if self.peek_char() != Some(close_delim) {
            return Err(self.error(&format!(
                "expected `,` or `{close_delim}` after citation key `{key}`"
            )));
        }

        let mut fields = IndexMap::<String, String>::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek_char() == Some(close_delim) {
                self.advance_char();
                break;
            }
            if self.is_eof() {
                return Err(self.error(&format!(
                    "unterminated `@{entry_type}{{{key}, ...}}`, expected `{close_delim}`"
                )));
            }
            let field_name = self.read_identifier().to_ascii_lowercase();
            if field_name.is_empty() {
                return Err(self.error("expected BibTeX field name"));
            }
            self.skip_ws_and_comments();
            if self.peek_char() != Some('=') {
                return Err(self.error(&format!("expected `=` after field `{field_name}`")));
            }
            self.advance_char();
            let raw_value = self.parse_field_value()?;
            fields.insert(field_name, raw_value);
            self.skip_ws_and_comments();
            if self.peek_char() == Some(',') {
                self.advance_char();
            } else if self.peek_char() != Some(close_delim) {
                return Err(self.error(&format!(
                    "expected `,` or `{close_delim}` after field value"
                )));
            }
        }

        Ok(Self::build_entry(
            self.source_path,
            entry_type,
            key,
            key_line,
            u32::try_from(key_start).unwrap_or(u32::MAX),
            u32::try_from(key_end).unwrap_or(u32::MAX),
            &fields,
        ))
    }

    fn parse_field_value(&mut self) -> Result<String, BibLoadError> {
        let mut combined = String::new();
        loop {
            self.skip_ws_and_comments();
            let part = match self.peek_char() {
                Some('{') => self.read_braced_value()?,
                Some('"') => self.read_quoted_value()?,
                Some(ch) if ch.is_ascii_digit() => self.read_number(),
                Some(_) => {
                    let ident = self.read_identifier();
                    if ident.is_empty() {
                        return Err(self.error("expected BibTeX field value"));
                    }
                    let lower = ident.to_ascii_lowercase();
                    self.macros.get(&lower).cloned().unwrap_or(ident)
                }
                None => return Err(self.error("unexpected end of file in BibTeX field value")),
            };
            combined.push_str(&part);
            self.skip_ws_and_comments();
            if self.peek_char() == Some('#') {
                self.advance_char();
                continue;
            }
            break;
        }
        Ok(combined)
    }

    fn read_braced_value(&mut self) -> Result<String, BibLoadError> {
        // Consume opening '{'
        self.advance_char();
        let mut depth = 1_u32;
        let mut out = String::new();
        while let Some(ch) = self.peek_char() {
            self.advance_char();
            if ch == '\\' {
                out.push(ch);
                if let Some(next) = self.peek_char() {
                    self.advance_char();
                    out.push(next);
                }
                continue;
            }
            if ch == '{' {
                depth += 1;
                out.push(ch);
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    return Ok(out);
                }
                out.push(ch);
            } else {
                out.push(ch);
            }
        }
        Err(self.error("unterminated `{...}` value in BibTeX entry"))
    }

    fn read_quoted_value(&mut self) -> Result<String, BibLoadError> {
        // Consume opening '"'
        self.advance_char();
        let mut depth = 0_u32;
        let mut out = String::new();
        while let Some(ch) = self.peek_char() {
            self.advance_char();
            if ch == '\\' {
                out.push(ch);
                if let Some(next) = self.peek_char() {
                    self.advance_char();
                    out.push(next);
                }
                continue;
            }
            if ch == '{' {
                depth += 1;
                out.push(ch);
            } else if ch == '}' && depth > 0 {
                depth -= 1;
                out.push(ch);
            } else if ch == '"' && depth == 0 {
                return Ok(out);
            } else {
                out.push(ch);
            }
        }
        Err(self.error("unterminated `\"...\"` string value in BibTeX entry"))
    }

    fn read_number(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() {
                self.advance_char();
            } else {
                break;
            }
        }
        self.input[start..self.pos].to_owned()
    }

    fn read_identifier(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.') {
                self.advance_char();
            } else {
                break;
            }
        }
        self.input[start..self.pos].to_owned()
    }

    fn read_citation_key(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() || matches!(ch, ',' | '}' | ')' | '{' | '(' | '=' | '"') {
                break;
            }
            self.advance_char();
        }
        self.input[start..self.pos].to_owned()
    }

    fn skip_ws_and_comments(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.advance_char();
            } else if ch == '%' {
                while let Some(c) = self.peek_char() {
                    self.advance_char();
                    if c == '\n' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }

    fn error(&self, message: &str) -> BibLoadError {
        BibLoadError::Parse {
            source_path: self.source_path.to_owned(),
            line: self.line,
            column: self.column,
            message: message.to_owned(),
        }
    }

    fn build_entry(
        source_path: &str,
        entry_type: &str,
        key: String,
        source_line: u32,
        source_byte_start: u32,
        source_byte_end: u32,
        fields: &IndexMap<String, String>,
    ) -> BibEntry {
        let field_text = |name: &str| {
            fields
                .get(name)
                .map(|raw| Self::decode_latex_text(raw, false))
                .filter(|value| !value.is_empty())
        };
        let authors = fields
            .get("author")
            .map(|raw| Self::parse_people(raw))
            .unwrap_or_default();
        let editors = fields
            .get("editor")
            .map(|raw| Self::parse_people(raw))
            .unwrap_or_default();
        let title = field_text("title").unwrap_or_default();
        let container_title = field_text("journal")
            .or_else(|| field_text("journaltitle"))
            .or_else(|| field_text("booktitle"));
        let publisher = field_text("publisher");
        let address = field_text("address").or_else(|| field_text("location"));
        let school = field_text("school")
            .or_else(|| field_text("institution"))
            .or_else(|| field_text("organization"));
        let edition = field_text("edition");
        let volume = field_text("volume");
        let number = field_text("number").or_else(|| field_text("issue"));
        let pages = fields
            .get("pages")
            .map(|raw| Self::normalize_pages(&Self::decode_latex_text(raw, true)))
            .filter(|value| !value.is_empty());
        let date = Self::parse_date_fields(fields);
        let accessed = fields
            .get("urldate")
            .and_then(|raw| Self::parse_iso_date(&Self::decode_latex_text(raw, false)));
        let doi = field_text("doi");
        let url = fields
            .get("url")
            .map(|raw| raw.trim().to_owned())
            .filter(|value| !value.is_empty());
        let note = field_text("note");

        BibEntry {
            key,
            kind: BibEntryKind::from_bibtex(entry_type),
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
        }
    }

    fn parse_date_fields(fields: &IndexMap<String, String>) -> Option<BibDate> {
        if let Some(date_raw) = fields.get("date") {
            let decoded = Self::decode_latex_text(date_raw, false);
            if let Some(parsed) = Self::parse_iso_date(&decoded) {
                return Some(parsed);
            }
        }
        let year_raw = fields
            .get("year")
            .map(|raw| Self::decode_latex_text(raw, false))
            .filter(|value| !value.is_empty());
        let year = year_raw
            .as_deref()
            .and_then(|value| value.trim().parse::<i32>().ok());
        let month = fields
            .get("month")
            .and_then(|raw| Self::parse_month(&Self::decode_latex_text(raw, false)));
        let day = fields.get("day").and_then(|raw| {
            Self::decode_latex_text(raw, false)
                .trim()
                .parse::<u8>()
                .ok()
        });
        if year.is_some() || year_raw.is_some() {
            Some(BibDate {
                year,
                month,
                day,
                raw: year_raw,
            })
        } else {
            None
        }
    }

    fn parse_iso_date(raw: &str) -> Option<BibDate> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut parts = trimmed.split('-');
        let year = parts.next()?.trim().parse::<i32>().ok();
        let month = parts.next().and_then(|p| p.trim().parse::<u8>().ok());
        let day = parts.next().and_then(|p| p.trim().parse::<u8>().ok());
        Some(BibDate {
            year,
            month,
            day,
            raw: Some(trimmed.to_owned()),
        })
    }

    fn parse_month(raw: &str) -> Option<u8> {
        let lower = raw.trim().to_ascii_lowercase();
        if let Ok(num) = lower.parse::<u8>()
            && (1..=12).contains(&num)
        {
            return Some(num);
        }
        match lower.get(..3).unwrap_or("") {
            "jan" => Some(1),
            "feb" => Some(2),
            "mar" => Some(3),
            "apr" => Some(4),
            "may" => Some(5),
            "jun" => Some(6),
            "jul" => Some(7),
            "aug" => Some(8),
            "sep" => Some(9),
            "oct" => Some(10),
            "nov" => Some(11),
            "dec" => Some(12),
            _ => None,
        }
    }

    fn normalize_pages(raw: &str) -> String {
        raw.replace("--", "-")
            .replace('–', "-")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Splits BibTeX `author`/`editor` field on top-level `and` delimiters.
    fn parse_people(raw: &str) -> Vec<BibPerson> {
        let chunks = Self::split_top_level_and(raw);
        chunks
            .into_iter()
            .filter_map(|chunk| Self::parse_single_person(&chunk))
            .collect()
    }

    fn split_top_level_and(raw: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut current = String::new();
        let bytes = raw.as_bytes();
        let mut i = 0;
        let mut depth = 0_u32;
        while i < bytes.len() {
            let ch = raw[i..].chars().next().expect("valid utf-8 boundary");
            if ch == '{' {
                depth += 1;
                current.push(ch);
                i += 1;
                continue;
            }
            if ch == '}' {
                depth = depth.saturating_sub(1);
                current.push(ch);
                i += 1;
                continue;
            }
            if depth == 0 && ch.is_whitespace() {
                let ws_start = i;
                while i < bytes.len() && raw[i..].chars().next().is_some_and(char::is_whitespace) {
                    i += raw[i..].chars().next().expect("char").len_utf8();
                }
                if i + 3 <= bytes.len()
                    && raw[i..i + 3].eq_ignore_ascii_case("and")
                    && raw[i + 3..].chars().next().is_some_and(char::is_whitespace)
                {
                    parts.push(current.trim().to_owned());
                    current.clear();
                    i += 3;
                    while i < bytes.len()
                        && raw[i..].chars().next().is_some_and(char::is_whitespace)
                    {
                        i += raw[i..].chars().next().expect("char").len_utf8();
                    }
                    continue;
                }
                current.push_str(&raw[ws_start..i]);
                continue;
            }
            current.push(ch);
            i += ch.len_utf8();
        }
        let tail = current.trim();
        if !tail.is_empty() {
            parts.push(tail.to_owned());
        }
        parts
    }

    fn parse_single_person(raw: &str) -> Option<BibPerson> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        // Corporate / braced literal author like `{World Health Organization}`
        if trimmed.starts_with('{')
            && trimmed.ends_with('}')
            && Self::is_single_braced_group(trimmed)
        {
            let decoded = Self::decode_latex_text(&trimmed[1..trimmed.len() - 1], false);
            return (!decoded.is_empty()).then(|| BibPerson::literal(decoded));
        }

        let comma_parts = Self::split_top_level_comma(trimmed);
        if comma_parts.len() >= 2 {
            let family = Self::decode_latex_text(&comma_parts[0], false);
            let given = Self::decode_latex_text(comma_parts.last().expect("len >= 2"), false);
            if family.is_empty() && given.is_empty() {
                return None;
            }
            return Some(BibPerson::new(family, given));
        }

        let decoded = Self::decode_latex_text(trimmed, false);
        if decoded.is_empty() {
            return None;
        }
        // CJK single-token names (e.g., "于红刚") remain intact literal names
        if BibPerson::is_cjk_str(&decoded) && !decoded.contains(char::is_whitespace) {
            return Some(BibPerson::literal(decoded));
        }
        let tokens: Vec<&str> = decoded.split_whitespace().collect();
        if tokens.len() == 1 {
            return Some(BibPerson::literal(tokens[0].to_owned()));
        }
        // Detect lowercase von-particles before surname (e.g. "Ludwig van Beethoven")
        let mut family_start = tokens.len() - 1;
        while family_start > 1
            && tokens[family_start - 1]
                .chars()
                .next()
                .is_some_and(char::is_lowercase)
        {
            family_start -= 1;
        }
        let given = tokens[..family_start].join(" ");
        let family = tokens[family_start..].join(" ");
        Some(BibPerson::new(family, given))
    }

    fn is_single_braced_group(raw: &str) -> bool {
        let mut depth = 0_u32;
        for (idx, ch) in raw.char_indices() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
                if depth == 0 && idx + 1 < raw.len() {
                    return false;
                }
            }
        }
        depth == 0
    }

    fn split_top_level_comma(raw: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut current = String::new();
        let mut depth = 0_u32;
        for ch in raw.chars() {
            if ch == '{' {
                depth += 1;
                current.push(ch);
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
                current.push(ch);
            } else if ch == ',' && depth == 0 {
                parts.push(current.trim().to_owned());
                current.clear();
            } else {
                current.push(ch);
            }
        }
        parts.push(current.trim().to_owned());
        parts
    }

    /// Decodes BibTeX LaTeX accents, escapes, dashes, and strips protective braces.
    pub(crate) fn decode_latex_text(raw: &str, preserve_double_dash: bool) -> String {
        let mut out = String::with_capacity(raw.len());
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0;
        let mut prev_ws = true;
        while i < chars.len() {
            let ch = chars[i];
            if ch == '{' || ch == '}' {
                i += 1;
                continue;
            }
            if ch.is_whitespace() {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
                i += 1;
                continue;
            }
            if ch == '~' {
                out.push('\u{00A0}');
                prev_ws = false;
                i += 1;
                continue;
            }
            if ch == '-' && !preserve_double_dash {
                if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] == '-' {
                    out.push('—');
                    prev_ws = false;
                    i += 3;
                    continue;
                }
                if i + 1 < chars.len() && chars[i + 1] == '-' {
                    out.push('–');
                    prev_ws = false;
                    i += 2;
                    continue;
                }
            }
            if ch == '\\' && i + 1 < chars.len() {
                let next = chars[i + 1];
                if matches!(next, '&' | '%' | '_' | '$' | '#' | '{' | '}') {
                    out.push(next);
                    prev_ws = false;
                    i += 2;
                    continue;
                }
                if let Some((decoded, consumed)) = Self::decode_accent(&chars[i..]) {
                    out.push_str(&decoded);
                    prev_ws = false;
                    i += consumed;
                    continue;
                }
                if let Some((decoded, consumed)) = Self::decode_command(&chars[i..]) {
                    out.push_str(&decoded);
                    prev_ws = false;
                    i += consumed;
                    continue;
                }
            }
            out.push(ch);
            prev_ws = false;
            i += 1;
        }
        out.trim().to_owned()
    }

    fn decode_accent(slice: &[char]) -> Option<(String, usize)> {
        if slice.len() < 3 || slice[0] != '\\' {
            return None;
        }
        let accent = slice[1];
        if !matches!(
            accent,
            '"' | '\'' | '`' | '^' | '~' | '=' | '.' | 'c' | 'v' | 'u' | 'r'
        ) {
            return None;
        }
        let mut idx = 2;
        if accent.is_ascii_alphabetic() {
            // Require either `{` or whitespace after letter accent command like `\c{c}` or `\v s`
            if slice.get(idx) == Some(&' ') {
                idx += 1;
            } else if slice.get(idx) != Some(&'{') {
                return None;
            }
        }
        let braced = slice.get(idx) == Some(&'{');
        if braced {
            idx += 1;
        }
        let target = *slice.get(idx)?;
        idx += 1;
        if braced {
            if slice.get(idx) == Some(&'}') {
                idx += 1;
            } else {
                return None;
            }
        }
        let composed = Self::compose_accent(accent, target)?;
        Some((composed.to_string(), idx))
    }

    fn compose_accent(accent: char, base: char) -> Option<char> {
        match (accent, base) {
            ('"', 'a') => Some('ä'),
            ('"', 'e') => Some('ë'),
            ('"', 'i') => Some('ï'),
            ('"', 'o') => Some('ö'),
            ('"', 'u') => Some('ü'),
            ('"', 'y') => Some('ÿ'),
            ('"', 'A') => Some('Ä'),
            ('"', 'E') => Some('Ë'),
            ('"', 'I') => Some('Ï'),
            ('"', 'O') => Some('Ö'),
            ('"', 'U') => Some('Ü'),
            ('\'', 'a') => Some('á'),
            ('\'', 'e') => Some('é'),
            ('\'', 'i') => Some('í'),
            ('\'', 'o') => Some('ó'),
            ('\'', 'u') => Some('ú'),
            ('\'', 'y') => Some('ý'),
            ('\'', 'c') => Some('ć'),
            ('\'', 'n') => Some('ń'),
            ('\'', 's') => Some('ś'),
            ('\'', 'z') => Some('ź'),
            ('\'', 'A') => Some('Á'),
            ('\'', 'E') => Some('É'),
            ('\'', 'I') => Some('Í'),
            ('\'', 'O') => Some('Ó'),
            ('\'', 'U') => Some('Ú'),
            ('`', 'a') => Some('à'),
            ('`', 'e') => Some('è'),
            ('`', 'i') => Some('ì'),
            ('`', 'o') => Some('ò'),
            ('`', 'u') => Some('ù'),
            ('^', 'a') => Some('â'),
            ('^', 'e') => Some('ê'),
            ('^', 'i') => Some('î'),
            ('^', 'o') => Some('ô'),
            ('^', 'u') => Some('û'),
            ('~', 'a') => Some('ã'),
            ('~', 'n') => Some('ñ'),
            ('~', 'o') => Some('õ'),
            ('~', 'N') => Some('Ñ'),
            ('c', 'c') => Some('ç'),
            ('c', 'C') => Some('Ç'),
            ('v', 'c') => Some('č'),
            ('v', 's') => Some('š'),
            ('v', 'z') => Some('ž'),
            ('v', 'S') => Some('Š'),
            ('r', 'a') => Some('å'),
            ('r', 'A') => Some('Å'),
            _ => None,
        }
    }

    fn decode_command(slice: &[char]) -> Option<(String, usize)> {
        if slice.len() < 2 || slice[0] != '\\' || !slice[1].is_ascii_alphabetic() {
            return None;
        }
        let mut end = 2;
        while end < slice.len() && slice[end].is_ascii_alphabetic() {
            end += 1;
        }
        let cmd: String = slice[1..end].iter().collect();
        let replacement = match cmd.as_str() {
            "o" => "ø",
            "O" => "Ø",
            "l" => "ł",
            "L" => "Ł",
            "ae" => "æ",
            "AE" => "Æ",
            "oe" => "œ",
            "OE" => "Œ",
            "ss" => "ß",
            "aa" => "å",
            "AA" => "Å",
            "textendash" => "–",
            "textemdash" => "—",
            "textquotedblleft" => "“",
            "textquotedblright" => "”",
            "textquoteleft" => "‘",
            "textquoteright" => "’",
            "emph" | "textit" | "textbf" | "textrm" | "texttt" => return None,
            _ => return None,
        };
        // Consume optional empty `{}` or trailing space after control word
        if end + 1 < slice.len() && slice[end] == '{' && slice[end + 1] == '}' {
            end += 2;
        } else if end < slice.len() && slice[end] == ' ' {
            end += 1;
        }
        Some((replacement.to_owned(), end))
    }
}
