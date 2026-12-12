//! Pure-Rust, zero-dependency BibTeX and CSL-JSON bibliography engine.
//!
//! Provides parsing, canonical entry representation, deterministic ordering, citation compression,
//! and structured multi-style bibliography formatting (GB/T 7714-2015, IEEE, APA, MLA, Chicago).

mod bibtex;
mod csl_json;
mod formatter;

use std::fmt;

use indexmap::IndexMap;

pub(crate) use bibtex::BibtexParser;
pub(crate) use csl_json::CslJsonParser;
pub(crate) use formatter::{BibFormatter, BibSpan, CitationItem, CitationPart};

/// Supported citation and bibliography formatting styles.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CitationStyle {
    /// Chinese national standard GB/T 7714-2015 (numeric sequential).
    #[default]
    GbT7714,
    /// IEEE numeric bracket style.
    Ieee,
    /// APA 7th edition author-year style.
    Apa,
    /// MLA 9th edition author-page/author style.
    Mla,
    /// Chicago author-date style.
    Chicago,
}

impl CitationStyle {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "gb_t_7714" => Some(Self::GbT7714),
            "ieee" => Some(Self::Ieee),
            "apa" => Some(Self::Apa),
            "mla" => Some(Self::Mla),
            "chicago" | "chicago_author_date" => Some(Self::Chicago),
            _ => None,
        }
    }

    pub(crate) const fn is_numeric(self) -> bool {
        matches!(self, Self::GbT7714 | Self::Ieee)
    }

    pub(crate) const fn default_superscript(self) -> bool {
        matches!(self, Self::GbT7714)
    }

    pub(crate) const fn default_sort(self) -> BibSortOrder {
        if self.is_numeric() {
            BibSortOrder::CitationOrder
        } else {
            BibSortOrder::AuthorYear
        }
    }
}

/// Ordering strategy for rendered bibliography entries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BibSortOrder {
    /// Order entries by their first appearance in the document.
    CitationOrder,
    /// Order entries alphabetically by primary author family name, then year, then title.
    AuthorYear,
    /// Preserve the original order in the `.bib` / CSL-JSON source files.
    SourceOrder,
}

impl BibSortOrder {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "citation_order" => Some(Self::CitationOrder),
            "author_year" => Some(Self::AuthorYear),
            "source_order" => Some(Self::SourceOrder),
            _ => None,
        }
    }
}

/// Inline rendering mode for a single `@cite(...)` occurrence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CitationMode {
    /// Superscript numeric bracket (`^[1-3]^`), standard in GB/T 7714 prose.
    Superscript,
    /// Normal-baseline citation (`[1-3]` or `(Knuth, 1984)`).
    Inline,
    /// Narrative author-year citation (`Knuth (1984)`) or inline numeric (`[1]`).
    Narrative,
}

impl CitationMode {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "superscript" => Some(Self::Superscript),
            "inline" => Some(Self::Inline),
            "narrative" => Some(Self::Narrative),
            _ => None,
        }
    }
}

/// Canonical bibliography entry kind spanning BibTeX and CSL-JSON types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BibEntryKind {
    Article,
    Book,
    InProceedings,
    InCollection,
    InBook,
    PhdThesis,
    MastersThesis,
    TechReport,
    Standard,
    Patent,
    Online,
    Unpublished,
    Misc,
}

impl BibEntryKind {
    pub(crate) fn from_bibtex(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "article" => Self::Article,
            "book" | "booklet" => Self::Book,
            "inproceedings" | "conference" | "proceedings" => Self::InProceedings,
            "incollection" => Self::InCollection,
            "inbook" => Self::InBook,
            "phdthesis" => Self::PhdThesis,
            "mastersthesis" => Self::MastersThesis,
            "techreport" | "report" | "manual" => Self::TechReport,
            "standard" => Self::Standard,
            "patent" => Self::Patent,
            "online" | "electronic" | "webpage" | "www" => Self::Online,
            "unpublished" => Self::Unpublished,
            _ => Self::Misc,
        }
    }

    pub(crate) fn from_csl(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "article" | "article-journal" | "article-magazine" | "article-newspaper" => {
                Self::Article
            }
            "book" => Self::Book,
            "paper-conference" => Self::InProceedings,
            "chapter" | "entry-encyclopedia" | "entry-dictionary" => Self::InCollection,
            "thesis" => Self::PhdThesis,
            "report" | "document" => Self::TechReport,
            "standard" => Self::Standard,
            "patent" => Self::Patent,
            "webpage" | "post-weblog" | "post" | "software" | "dataset" => Self::Online,
            "manuscript" => Self::Unpublished,
            _ => Self::Misc,
        }
    }

    /// Returns the GB/T 7714-2015 document type code (e.g., `J`, `M`, `C`, `D`, `EB/OL`).
    pub(crate) const fn gbt_type_code(self, has_url: bool, has_pages_or_vol: bool) -> &'static str {
        match self {
            Self::Article => {
                if has_url && !has_pages_or_vol {
                    "J/OL"
                } else {
                    "J"
                }
            }
            Self::Book | Self::InCollection | Self::InBook => "M",
            Self::InProceedings => "C",
            Self::PhdThesis | Self::MastersThesis => "D",
            Self::TechReport => "R",
            Self::Standard => "S",
            Self::Patent => "P",
            Self::Online => "EB/OL",
            Self::Unpublished | Self::Misc => {
                if has_url {
                    "EB/OL"
                } else {
                    "Z"
                }
            }
        }
    }
}

/// A parsed author or editor name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BibPerson {
    family: String,
    given: String,
    literal: Option<String>,
}

impl BibPerson {
    pub(crate) fn new(family: String, given: String) -> Self {
        Self {
            family,
            given,
            literal: None,
        }
    }

    pub(crate) fn literal(name: String) -> Self {
        Self {
            family: String::new(),
            given: String::new(),
            literal: Some(name),
        }
    }

    pub(crate) fn is_cjk_str(value: &str) -> bool {
        value.chars().any(|ch| {
            matches!(
                ch as u32,
                0x3400..=0x4DBF
                    | 0x4E00..=0x9FFF
                    | 0xF900..=0xFAFF
                    | 0x20000..=0x2A6DF
                    | 0x3040..=0x30FF
                    | 0xAC00..=0xD7AF
            )
        })
    }

    pub(crate) fn is_cjk(&self) -> bool {
        self.literal.as_deref().is_some_and(Self::is_cjk_str)
            || Self::is_cjk_str(&self.family)
            || Self::is_cjk_str(&self.given)
    }

    pub(crate) fn family_name(&self) -> &str {
        if let Some(literal) = &self.literal {
            literal
        } else {
            &self.family
        }
    }

    /// Formats uppercase initials without periods, separated by single spaces (e.g. `K R` or `D E`).
    pub(crate) fn initials_plain(&self) -> String {
        Self::extract_initials(&self.given, false)
    }

    /// Formats uppercase initials with periods (e.g. `K. R.` or `D. E.`).
    pub(crate) fn initials_dotted(&self) -> String {
        Self::extract_initials(&self.given, true)
    }

    fn extract_initials(given: &str, with_dots: bool) -> String {
        let mut parts = Vec::new();
        for token in given.split_whitespace() {
            let trimmed = token.trim_matches(|ch: char| ch == '.' || ch == ',');
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.contains('-') {
                let mut hyphen_parts = Vec::new();
                for sub in trimmed.split('-') {
                    if let Some(ch) = sub.chars().find(|ch| ch.is_alphabetic()) {
                        let upper: String = ch.to_uppercase().collect();
                        if with_dots {
                            hyphen_parts.push(format!("{upper}."));
                        } else {
                            hyphen_parts.push(upper);
                        }
                    }
                }
                if !hyphen_parts.is_empty() {
                    parts.push(hyphen_parts.join("-"));
                }
            } else if let Some(ch) = trimmed.chars().find(|ch| ch.is_alphabetic()) {
                let upper: String = ch.to_uppercase().collect();
                if with_dots {
                    parts.push(format!("{upper}."));
                } else {
                    parts.push(upper);
                }
            }
        }
        parts.join(" ")
    }

    /// Formats author according to GB/T 7714-2015 (`于红刚` or `Ma J` / `Randel K R`).
    pub(crate) fn gbt_name(&self) -> String {
        if let Some(literal) = &self.literal {
            return literal.clone();
        }
        if self.is_cjk() {
            if self.given.is_empty() {
                return self.family.clone();
            }
            return format!("{}{}", self.family, self.given);
        }
        let initials = self.initials_plain();
        if initials.is_empty() {
            self.family.clone()
        } else {
            format!("{} {initials}", self.family)
        }
    }

    /// Formats author according to IEEE (`J. Ma` or `于红刚`).
    pub(crate) fn ieee_name(&self) -> String {
        if let Some(literal) = &self.literal {
            return literal.clone();
        }
        if self.is_cjk() {
            return format!("{}{}", self.family, self.given);
        }
        let initials = self.initials_dotted();
        if initials.is_empty() {
            self.family.clone()
        } else {
            format!("{initials} {}", self.family)
        }
    }

    /// Formats author according to APA (`Ma, J.` or `于红刚`).
    pub(crate) fn apa_name(&self) -> String {
        if let Some(literal) = &self.literal {
            return literal.clone();
        }
        if self.is_cjk() {
            return format!("{}{}", self.family, self.given);
        }
        let initials = self.initials_dotted();
        if initials.is_empty() {
            self.family.clone()
        } else {
            format!("{}, {initials}", self.family)
        }
    }

    /// Formats first author in MLA / Chicago (`Ma, Jun` or `于红刚`).
    pub(crate) fn inverted_full_name(&self) -> String {
        if let Some(literal) = &self.literal {
            return literal.clone();
        }
        if self.is_cjk() {
            return format!("{}{}", self.family, self.given);
        }
        if self.given.is_empty() {
            self.family.clone()
        } else {
            format!("{}, {}", self.family, self.given)
        }
    }

    /// Formats subsequent author in MLA / Chicago (`Jun Ma` or `于红刚`).
    pub(crate) fn direct_full_name(&self) -> String {
        if let Some(literal) = &self.literal {
            return literal.clone();
        }
        if self.is_cjk() {
            return format!("{}{}", self.family, self.given);
        }
        if self.given.is_empty() {
            self.family.clone()
        } else {
            format!("{} {}", self.given, self.family)
        }
    }

    pub(crate) fn sort_key(&self) -> String {
        if let Some(literal) = &self.literal {
            literal.to_lowercase()
        } else {
            format!(
                "{} {}",
                self.family.to_lowercase(),
                self.given.to_lowercase()
            )
        }
    }
}

/// Publication or access date.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct BibDate {
    pub(crate) year: Option<i32>,
    pub(crate) month: Option<u8>,
    pub(crate) day: Option<u8>,
    pub(crate) raw: Option<String>,
}

impl BibDate {
    pub(crate) fn year_text(&self) -> Option<String> {
        if let Some(year) = self.year {
            return Some(year.to_string());
        }
        self.raw.clone()
    }

    pub(crate) fn iso_date(&self) -> Option<String> {
        let Some(year) = self.year else {
            return self.raw.clone();
        };
        match (self.month, self.day) {
            (Some(month), Some(day)) => Some(format!("{year:04}-{month:02}-{day:02}")),
            (Some(month), None) => Some(format!("{year:04}-{month:02}")),
            _ => Some(format!("{year:04}")),
        }
    }
}

/// One normalized bibliography record from a `.bib` or CSL-JSON file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BibEntry {
    pub(crate) key: String,
    pub(crate) kind: BibEntryKind,
    pub(crate) title: String,
    pub(crate) authors: Vec<BibPerson>,
    pub(crate) editors: Vec<BibPerson>,
    pub(crate) container_title: Option<String>,
    pub(crate) publisher: Option<String>,
    pub(crate) address: Option<String>,
    pub(crate) school: Option<String>,
    pub(crate) edition: Option<String>,
    pub(crate) volume: Option<String>,
    pub(crate) number: Option<String>,
    pub(crate) pages: Option<String>,
    pub(crate) date: Option<BibDate>,
    pub(crate) accessed: Option<BibDate>,
    pub(crate) doi: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) source_path: String,
    pub(crate) source_line: u32,
    pub(crate) source_byte_start: u32,
    pub(crate) source_byte_end: u32,
}

impl BibEntry {
    pub(crate) fn year_text(&self) -> Option<String> {
        self.date.as_ref().and_then(BibDate::year_text)
    }

    pub(crate) fn primary_author_sort_key(&self) -> String {
        self.authors
            .first()
            .or_else(|| self.editors.first())
            .map_or_else(|| self.title.to_lowercase(), BibPerson::sort_key)
    }

    pub(crate) fn is_cjk_primary(&self) -> bool {
        if !self.authors.is_empty() {
            return self.authors.iter().any(BibPerson::is_cjk);
        }
        BibPerson::is_cjk_str(&self.title)
    }

    pub(crate) fn short_author_citation(&self) -> String {
        let people = if !self.authors.is_empty() {
            &self.authors
        } else {
            &self.editors
        };
        match people.as_slice() {
            [] => self.title.clone(),
            [one] => one.family_name().to_owned(),
            [first, second] => {
                if self.is_cjk_primary() {
                    format!("{}和{}", first.family_name(), second.family_name())
                } else {
                    format!("{} & {}", first.family_name(), second.family_name())
                }
            }
            [first, ..] => {
                if self.is_cjk_primary() {
                    format!("{}等", first.family_name())
                } else {
                    format!("{} et al.", first.family_name())
                }
            }
        }
    }
}

/// Error produced while parsing or merging a bibliography source file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum BibLoadError {
    Parse {
        source_path: String,
        line: u32,
        column: u32,
        message: String,
    },
    DuplicateKey {
        key: String,
        source_path: String,
        previous_source: String,
        line: u32,
    },
}

impl fmt::Display for BibLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse {
                source_path,
                line,
                column,
                message,
            } => write!(
                formatter,
                "invalid bibliography `{source_path}` at {line}:{column}: {message}"
            ),
            Self::DuplicateKey {
                key,
                source_path,
                previous_source,
                line,
            } => write!(
                formatter,
                "duplicate bibliography entry key `{key}` in `{source_path}` line {line} (previously defined in `{previous_source}`)"
            ),
        }
    }
}

/// Deterministic in-memory database of parsed bibliography entries across one or more source files.
#[derive(Clone, Debug, Default)]
pub(crate) struct BibDatabase {
    entries: IndexMap<String, BibEntry>,
}

impl BibDatabase {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Parses and merges one `.bib` or CSL-JSON file into the database.
    pub(crate) fn load_str(
        &mut self,
        source_path: &str,
        content: &str,
    ) -> Result<(), BibLoadError> {
        let trimmed = content.trim_start_matches('\u{FEFF}').trim_start();
        let is_json = source_path.to_ascii_lowercase().ends_with(".json")
            || trimmed.starts_with('[')
            || trimmed.starts_with('{');
        let parsed = if is_json {
            CslJsonParser::parse(source_path, content)?
        } else {
            BibtexParser::parse(source_path, content)?
        };
        for entry in parsed {
            if let Some(previous) = self.entries.get(&entry.key) {
                return Err(BibLoadError::DuplicateKey {
                    key: entry.key,
                    source_path: entry.source_path,
                    previous_source: previous.source_path.clone(),
                    line: entry.source_line,
                });
            }
            self.entries.insert(entry.key.clone(), entry);
        }
        Ok(())
    }

    pub(crate) fn get(&self, key: &str) -> Option<&BibEntry> {
        self.entries.get(key)
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = &BibEntry> {
        self.entries.values()
    }

    #[allow(dead_code)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bibtex_and_formats_gbt_ieee_apa() {
        let bib = r#"
@string{natcomm = "Nature Communications"}

@article{ma2024,
  author = {Ma, Jun and He, Yuting and Li, Feifei and Han, Lin and You, Chenyu and Wang, Bo},
  title = {Segment anything in medical images},
  journal = natcomm,
  year = 2024,
  volume = {15},
  pages = {654},
}

@article{yu2024,
  author = {于红刚 and 王洛伟},
  title = {上消化道内镜人工智能系统临床应用专家共识(2023，武汉)},
  journal = {中华消化内镜杂志},
  year = {2024},
  volume = {41},
  number = {2},
  pages = {85--96},
}

@inproceedings{pogorelov2017,
  author = {Pogorelov, Konstantin and Randel, Kristin Ranheim and Griwodz, Carsten and Eskeland, Sigrun Losada},
  title = {Kvasir: A multi-class image dataset for computer aided gastrointestinal disease detection},
  booktitle = {Proceedings of the 8th ACM on Multimedia Systems Conference},
  year = {2017},
  pages = {164--169},
}
"#;
        let mut db = BibDatabase::new();
        db.load_str("refs.bib", bib)
            .expect("valid bibtex should parse");
        assert_eq!(db.len(), 3);

        let ma = db.get("ma2024").expect("ma2024 present");
        let (_, ma_gbt) = BibFormatter::format_entry(CitationStyle::GbT7714, 1, ma, None);
        let ma_gbt_text = BibSpan::flatten(&ma_gbt);
        assert_eq!(
            ma_gbt_text,
            "Ma J, He Y, Li F, et al. Segment anything in medical images[J]. Nature Communications, 2024, 15: 654."
        );

        let yu = db.get("yu2024").expect("yu2024 present");
        let (_, yu_gbt) = BibFormatter::format_entry(CitationStyle::GbT7714, 2, yu, None);
        let yu_gbt_text = BibSpan::flatten(&yu_gbt);
        assert_eq!(
            yu_gbt_text,
            "于红刚, 王洛伟. 上消化道内镜人工智能系统临床应用专家共识(2023，武汉)[J]. 中华消化内镜杂志, 2024, 41(2): 85-96."
        );

        let kvasir = db.get("pogorelov2017").expect("pogorelov2017 present");
        let (_, kvasir_gbt) = BibFormatter::format_entry(CitationStyle::GbT7714, 3, kvasir, None);
        assert_eq!(
            BibSpan::flatten(&kvasir_gbt),
            "Pogorelov K, Randel K R, Griwodz C, et al. Kvasir: A multi-class image dataset for computer aided gastrointestinal disease detection[C]//Proceedings of the 8th ACM on Multimedia Systems Conference. 2017: 164-169."
        );

        let (_, ma_ieee) = BibFormatter::format_entry(CitationStyle::Ieee, 1, ma, None);
        assert!(
            ma_ieee
                .iter()
                .any(|s| matches!(s, BibSpan::Italic(t) if t == "Nature Communications"))
        );

        let (_, ma_apa) = BibFormatter::format_entry(CitationStyle::Apa, 1, ma, None);
        assert!(BibSpan::flatten(&ma_apa).contains("(2024)"));
    }

    #[test]
    fn parses_csl_json_and_compresses_numeric_ranges() {
        let json = r#"[
          {
            "id": "knuth1984",
            "type": "book",
            "title": "The TeXbook",
            "author": [{ "family": "Knuth", "given": "Donald Ervin" }],
            "publisher": "Addison-Wesley",
            "publisher-place": "Reading, MA",
            "issued": { "date-parts": [[1984]] }
          }
        ]"#;
        let mut db = BibDatabase::new();
        db.load_str("refs.json", json)
            .expect("valid CSL-JSON should parse");
        let knuth = db.get("knuth1984").expect("knuth1984 present");
        let (_, spans) = BibFormatter::format_entry(CitationStyle::GbT7714, 1, knuth, None);
        assert_eq!(
            BibSpan::flatten(&spans),
            "Knuth D E. The TeXbook[M]. Reading, MA: Addison-Wesley, 1984."
        );

        let items = vec![
            CitationItem::numeric("a", 1),
            CitationItem::numeric("b", 2),
            CitationItem::numeric("c", 3),
            CitationItem::numeric("e", 5),
            CitationItem::numeric("f", 6),
        ];
        let parts = BibFormatter::format_inline_citation(
            CitationStyle::GbT7714,
            CitationMode::Superscript,
            true,
            &items,
            None,
            None,
            None,
        );
        let rendered: String = parts.iter().map(CitationPart::text).collect();
        assert_eq!(rendered, "[1-3, 5, 6]");
    }
}
