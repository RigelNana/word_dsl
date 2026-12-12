use super::{BibEntry, BibEntryKind, BibPerson, CitationMode, CitationStyle};

/// A styled text fragment inside a formatted bibliography entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum BibSpan {
    Plain(String),
    Italic(String),
}

impl BibSpan {
    #[cfg(test)]
    pub(crate) fn flatten(spans: &[Self]) -> String {
        let mut out = String::new();
        for span in spans {
            match span {
                Self::Plain(text) | Self::Italic(text) => out.push_str(text),
            }
        }
        out
    }
}

/// One resolved citation reference supplied to inline citation formatting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CitationItem {
    pub(crate) key: String,
    pub(crate) number: usize,
    pub(crate) author_label: String,
    pub(crate) year_label: String,
}

impl CitationItem {
    #[cfg(test)]
    pub(crate) fn numeric(key: &str, number: usize) -> Self {
        Self {
            key: key.to_owned(),
            number,
            author_label: String::new(),
            year_label: String::new(),
        }
    }
}

/// One piece of a rendered inline citation, separating plain delimiters from clickable entry links.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CitationPart {
    Plain(String),
    Linked { text: String, key: String },
}

impl CitationPart {
    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        match self {
            Self::Plain(text) | Self::Linked { text, .. } => text,
        }
    }
}

/// Formats inline citations and bibliography entries across supported academic styles.
pub(crate) struct BibFormatter;

impl BibFormatter {
    /// Formats one inline `@cite(...)` occurrence into plain and linkable parts.
    pub(crate) fn format_inline_citation(
        style: CitationStyle,
        mode: CitationMode,
        compress: bool,
        items: &[CitationItem],
        locator: Option<&str>,
        prefix: Option<&str>,
        suffix: Option<&str>,
    ) -> Vec<CitationPart> {
        if style.is_numeric() {
            Self::format_numeric_citation(compress, items, locator, prefix, suffix)
        } else {
            Self::format_author_year_citation(style, mode, items, locator, prefix, suffix)
        }
    }

    fn format_numeric_citation(
        compress: bool,
        items: &[CitationItem],
        locator: Option<&str>,
        prefix: Option<&str>,
        suffix: Option<&str>,
    ) -> Vec<CitationPart> {
        let mut sorted: Vec<&CitationItem> = items.iter().collect();
        sorted.sort_by_key(|item| item.number);
        sorted.dedup_by_key(|item| item.number);

        let mut parts = Vec::new();
        parts.push(CitationPart::Plain("[".to_owned()));
        if let Some(prefix) = prefix.filter(|s| !s.is_empty()) {
            parts.push(CitationPart::Plain(prefix.to_owned()));
        }

        let mut index = 0;
        let mut first_group = true;
        while index < sorted.len() {
            if !first_group {
                parts.push(CitationPart::Plain(", ".to_owned()));
            }
            first_group = false;

            let start = index;
            let mut end = index;
            if compress {
                while end + 1 < sorted.len() && sorted[end + 1].number == sorted[end].number + 1 {
                    end += 1;
                }
            }
            let run_len = end - start + 1;
            if compress && run_len >= 3 {
                parts.push(CitationPart::Linked {
                    text: sorted[start].number.to_string(),
                    key: sorted[start].key.clone(),
                });
                parts.push(CitationPart::Plain("-".to_owned()));
                parts.push(CitationPart::Linked {
                    text: sorted[end].number.to_string(),
                    key: sorted[end].key.clone(),
                });
                index = end + 1;
            } else {
                parts.push(CitationPart::Linked {
                    text: sorted[start].number.to_string(),
                    key: sorted[start].key.clone(),
                });
                index = start + 1;
            }
        }

        if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
            parts.push(CitationPart::Plain(suffix.to_owned()));
        }
        parts.push(CitationPart::Plain("]".to_owned()));
        if let Some(locator) = locator.filter(|s| !s.is_empty()) {
            parts.push(CitationPart::Plain(locator.to_owned()));
        }
        parts
    }

    fn format_author_year_citation(
        style: CitationStyle,
        mode: CitationMode,
        items: &[CitationItem],
        locator: Option<&str>,
        prefix: Option<&str>,
        suffix: Option<&str>,
    ) -> Vec<CitationPart> {
        let mut parts = Vec::new();
        if mode == CitationMode::Narrative && items.len() == 1 {
            let item = &items[0];
            parts.push(CitationPart::Plain(format!("{} (", item.author_label)));
            let year = if item.year_label.is_empty() {
                "n.d.".to_owned()
            } else {
                item.year_label.clone()
            };
            parts.push(CitationPart::Linked {
                text: year,
                key: item.key.clone(),
            });
            if let Some(locator) = locator.filter(|s| !s.is_empty()) {
                parts.push(CitationPart::Plain(format!(", {locator}")));
            }
            parts.push(CitationPart::Plain(")".to_owned()));
            return parts;
        }

        parts.push(CitationPart::Plain("(".to_owned()));
        if let Some(prefix) = prefix.filter(|s| !s.is_empty()) {
            parts.push(CitationPart::Plain(prefix.to_owned()));
        }
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                parts.push(CitationPart::Plain("; ".to_owned()));
            }
            let text = match style {
                CitationStyle::Mla => item.author_label.clone(),
                CitationStyle::Chicago => {
                    if item.year_label.is_empty() {
                        item.author_label.clone()
                    } else {
                        format!("{} {}", item.author_label, item.year_label)
                    }
                }
                _ => {
                    let year = if item.year_label.is_empty() {
                        "n.d."
                    } else {
                        &item.year_label
                    };
                    format!("{}, {year}", item.author_label)
                }
            };
            parts.push(CitationPart::Linked {
                text,
                key: item.key.clone(),
            });
        }
        if let Some(locator) = locator.filter(|s| !s.is_empty()) {
            let sep = if style == CitationStyle::Mla {
                " "
            } else {
                ", "
            };
            parts.push(CitationPart::Plain(format!("{sep}{locator}")));
        }
        if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
            parts.push(CitationPart::Plain(suffix.to_owned()));
        }
        parts.push(CitationPart::Plain(")".to_owned()));
        parts
    }

    /// Formats one bibliography entry into `(optional_numeric_label, styled_body_spans)`.
    pub(crate) fn format_entry(
        style: CitationStyle,
        number: usize,
        entry: &BibEntry,
        year_suffix: Option<char>,
    ) -> (Option<String>, Vec<BibSpan>) {
        match style {
            CitationStyle::GbT7714 => (Some(format!("[{number}]")), Self::format_gbt_7714(entry)),
            CitationStyle::Ieee => (Some(format!("[{number}]")), Self::format_ieee(entry)),
            CitationStyle::Apa => (None, Self::format_apa(entry, year_suffix)),
            CitationStyle::Mla => (None, Self::format_mla(entry)),
            CitationStyle::Chicago => (None, Self::format_chicago(entry, year_suffix)),
        }
    }

    /// Formats a clean Markdown summary for LSP hover on `@cite("key")`.
    pub(crate) fn format_hover_summary(entry: &BibEntry) -> String {
        let (_, spans) = Self::format_entry(CitationStyle::GbT7714, 1, entry, None);
        let mut rendered = String::new();
        for span in spans {
            match span {
                BibSpan::Plain(text) => rendered.push_str(&text),
                BibSpan::Italic(text) => {
                    rendered.push('*');
                    rendered.push_str(&text);
                    rendered.push('*');
                }
            }
        }
        format!(
            "**`@{}`** (`{}:{}`)\n\n{}",
            entry.key, entry.source_path, entry.source_line, rendered
        )
    }

    fn format_gbt_7714(entry: &BibEntry) -> Vec<BibSpan> {
        let mut out = String::new();
        let people = if !entry.authors.is_empty() {
            &entry.authors
        } else {
            &entry.editors
        };
        if !people.is_empty() {
            out.push_str(&Self::format_gbt_authors(people, entry.is_cjk_primary()));
            out.push_str(". ");
        }

        let has_url = entry.url.is_some();
        let has_pages_or_vol =
            entry.pages.is_some() || entry.volume.is_some() || entry.number.is_some();
        let type_code = entry.kind.gbt_type_code(has_url, has_pages_or_vol);
        out.push_str(&entry.title);
        out.push('[');
        out.push_str(type_code);
        out.push(']');

        let year = entry.year_text();
        match entry.kind {
            BibEntryKind::Article => {
                out.push_str(". ");
                let mut parts = Vec::new();
                if let Some(journal) = &entry.container_title {
                    parts.push(journal.clone());
                }
                if let Some(year) = &year {
                    parts.push(year.clone());
                }
                let vol_issue =
                    Self::format_vol_issue(entry.volume.as_deref(), entry.number.as_deref());
                if !vol_issue.is_empty() {
                    parts.push(vol_issue);
                }
                out.push_str(&parts.join(", "));
                if let Some(pages) = &entry.pages {
                    out.push_str(": ");
                    out.push_str(pages);
                }
                Self::ensure_trailing_period(&mut out);
                if type_code == "J/OL"
                    && let Some(url) = &entry.url
                {
                    Self::append_gbt_online_tail(&mut out, entry.accessed.as_ref(), url);
                }
            }
            BibEntryKind::InProceedings | BibEntryKind::InCollection | BibEntryKind::InBook => {
                out.push_str("//");
                if let Some(container) = &entry.container_title {
                    out.push_str(container);
                    Self::ensure_trailing_period(&mut out);
                }
                let mut pub_part = String::new();
                if let Some(address) = &entry.address {
                    pub_part.push_str(address);
                    if entry.publisher.is_some() {
                        pub_part.push_str(": ");
                    }
                }
                if let Some(publisher) = &entry.publisher {
                    pub_part.push_str(publisher);
                }
                if !pub_part.is_empty() {
                    out.push(' ');
                    out.push_str(&pub_part);
                    if year.is_some() {
                        out.push_str(", ");
                    }
                } else if year.is_some() {
                    out.push(' ');
                }
                if let Some(year) = &year {
                    out.push_str(year);
                }
                if let Some(pages) = &entry.pages {
                    out.push_str(": ");
                    out.push_str(pages);
                }
                Self::ensure_trailing_period(&mut out);
            }
            BibEntryKind::PhdThesis | BibEntryKind::MastersThesis => {
                out.push_str(". ");
                let mut pub_part = String::new();
                if let Some(address) = &entry.address {
                    pub_part.push_str(address);
                    if entry.school.is_some() || entry.publisher.is_some() {
                        pub_part.push_str(": ");
                    }
                }
                if let Some(school) = entry.school.as_ref().or(entry.publisher.as_ref()) {
                    pub_part.push_str(school);
                }
                out.push_str(&pub_part);
                if let Some(year) = &year {
                    if !pub_part.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(year);
                }
                Self::ensure_trailing_period(&mut out);
            }
            BibEntryKind::Online => {
                out.push_str(". ");
                if let Some(publisher) = entry.publisher.as_ref().or(entry.container_title.as_ref())
                {
                    out.push_str(publisher);
                    if year.is_some() {
                        out.push_str(", ");
                    }
                }
                if let Some(year) = &year {
                    out.push_str(year);
                }
                if let Some(url) = &entry.url {
                    Self::append_gbt_online_tail(&mut out, entry.accessed.as_ref(), url);
                } else {
                    Self::ensure_trailing_period(&mut out);
                }
            }
            _ => {
                // Book, TechReport, Standard, Patent, Unpublished, Misc
                out.push_str(". ");
                if let Some(edition) = &entry.edition {
                    out.push_str(edition);
                    out.push_str(". ");
                }
                let mut pub_part = String::new();
                if let Some(address) = &entry.address {
                    pub_part.push_str(address);
                    if entry.publisher.is_some() || entry.school.is_some() {
                        pub_part.push_str(": ");
                    }
                }
                if let Some(publisher) = entry.publisher.as_ref().or(entry.school.as_ref()) {
                    pub_part.push_str(publisher);
                }
                out.push_str(&pub_part);
                if let Some(year) = &year {
                    if !pub_part.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(year);
                }
                if let Some(pages) = &entry.pages {
                    out.push_str(": ");
                    out.push_str(pages);
                }
                Self::ensure_trailing_period(&mut out);
                if type_code == "EB/OL"
                    && let Some(url) = &entry.url
                {
                    Self::append_gbt_online_tail(&mut out, entry.accessed.as_ref(), url);
                }
            }
        }
        vec![BibSpan::Plain(out)]
    }

    fn format_gbt_authors(people: &[BibPerson], is_cjk: bool) -> String {
        if people.len() <= 3 {
            people
                .iter()
                .map(BibPerson::gbt_name)
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            let first_three = people[..3]
                .iter()
                .map(BibPerson::gbt_name)
                .collect::<Vec<_>>()
                .join(", ");
            if is_cjk {
                format!("{first_three}, 等")
            } else {
                format!("{first_three}, et al")
            }
        }
    }

    fn append_gbt_online_tail(out: &mut String, accessed: Option<&super::BibDate>, url: &str) {
        if let Some(date) = accessed.and_then(super::BibDate::iso_date) {
            if !out.ends_with(' ') && !out.ends_with('.') {
                out.push(' ');
            }
            out.push('[');
            out.push_str(&date);
            out.push(']');
        }
        Self::ensure_trailing_period(out);
        out.push(' ');
        out.push_str(url);
        Self::ensure_trailing_period(out);
    }

    fn format_ieee(entry: &BibEntry) -> Vec<BibSpan> {
        let mut spans = Vec::new();
        let people = if !entry.authors.is_empty() {
            &entry.authors
        } else {
            &entry.editors
        };
        let mut prefix = String::new();
        if !people.is_empty() {
            if people.len() > 6 {
                prefix.push_str(&people[0].ieee_name());
                prefix.push_str(" et al.");
            } else if people.len() == 1 {
                prefix.push_str(&people[0].ieee_name());
            } else if people.len() == 2 {
                prefix.push_str(&people[0].ieee_name());
                prefix.push_str(" and ");
                prefix.push_str(&people[1].ieee_name());
            } else {
                let init = people[..people.len() - 1]
                    .iter()
                    .map(BibPerson::ieee_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                prefix.push_str(&init);
                prefix.push_str(", and ");
                prefix.push_str(&people[people.len() - 1].ieee_name());
            }
            prefix.push_str(", ");
        }

        let year = entry.year_text();
        if entry.kind == BibEntryKind::Book {
            if !prefix.is_empty() {
                spans.push(BibSpan::Plain(prefix));
            }
            spans.push(BibSpan::Italic(entry.title.clone()));
            let mut tail = String::new();
            if let Some(address) = &entry.address {
                tail.push_str(". ");
                tail.push_str(address);
                if entry.publisher.is_some() {
                    tail.push_str(": ");
                }
            } else if entry.publisher.is_some() {
                tail.push_str(". ");
            }
            if let Some(publisher) = &entry.publisher {
                tail.push_str(publisher);
            }
            if let Some(year) = &year {
                tail.push_str(", ");
                tail.push_str(year);
            }
            Self::ensure_trailing_period(&mut tail);
            spans.push(BibSpan::Plain(tail));
            return spans;
        }

        prefix.push('"');
        prefix.push_str(&entry.title);
        prefix.push_str(",\" ");
        if entry.kind == BibEntryKind::InProceedings {
            prefix.push_str("in ");
        }
        spans.push(BibSpan::Plain(prefix));
        if let Some(container) = &entry.container_title {
            spans.push(BibSpan::Italic(container.clone()));
        }
        let mut tail = String::new();
        if let Some(vol) = &entry.volume {
            tail.push_str(", vol. ");
            tail.push_str(vol);
        }
        if let Some(num) = &entry.number {
            tail.push_str(", no. ");
            tail.push_str(num);
        }
        if let Some(pages) = &entry.pages {
            if pages.contains('-') {
                tail.push_str(", pp. ");
            } else {
                tail.push_str(", p. ");
            }
            tail.push_str(pages);
        }
        if let Some(school) = entry.school.as_ref().filter(|_| {
            matches!(
                entry.kind,
                BibEntryKind::PhdThesis | BibEntryKind::MastersThesis
            )
        }) {
            tail.push_str(", ");
            tail.push_str(school);
        }
        if let Some(year) = &year {
            tail.push_str(", ");
            tail.push_str(year);
        }
        Self::ensure_trailing_period(&mut tail);
        spans.push(BibSpan::Plain(tail));
        spans
    }

    fn format_apa(entry: &BibEntry, year_suffix: Option<char>) -> Vec<BibSpan> {
        let mut spans = Vec::new();
        let people = if !entry.authors.is_empty() {
            &entry.authors
        } else {
            &entry.editors
        };
        let mut lead = String::new();
        if !people.is_empty() {
            if people.len() == 1 {
                lead.push_str(&people[0].apa_name());
            } else if people.len() <= 20 {
                let init = people[..people.len() - 1]
                    .iter()
                    .map(BibPerson::apa_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                lead.push_str(&init);
                lead.push_str(", & ");
                lead.push_str(&people[people.len() - 1].apa_name());
            } else {
                let init = people[..19]
                    .iter()
                    .map(BibPerson::apa_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                lead.push_str(&init);
                lead.push_str(", ... ");
                lead.push_str(&people[people.len() - 1].apa_name());
            }
            lead.push(' ');
        }
        let year = entry.year_text().unwrap_or_else(|| "n.d.".to_owned());
        lead.push('(');
        lead.push_str(&year);
        if let Some(suffix) = year_suffix {
            lead.push(suffix);
        }
        lead.push_str("). ");

        if entry.kind == BibEntryKind::Book {
            spans.push(BibSpan::Plain(lead));
            spans.push(BibSpan::Italic(entry.title.clone()));
            let mut tail = String::from(". ");
            if let Some(publisher) = &entry.publisher {
                tail.push_str(publisher);
                Self::ensure_trailing_period(&mut tail);
            }
            spans.push(BibSpan::Plain(tail));
            return spans;
        }

        lead.push_str(&entry.title);
        Self::ensure_trailing_period(&mut lead);
        lead.push(' ');
        spans.push(BibSpan::Plain(lead));

        if let Some(container) = &entry.container_title {
            spans.push(BibSpan::Italic(container.clone()));
        }
        if let Some(vol) = &entry.volume {
            spans.push(BibSpan::Plain(", ".to_owned()));
            spans.push(BibSpan::Italic(vol.clone()));
            if let Some(num) = &entry.number {
                spans.push(BibSpan::Plain(format!("({num})")));
            }
        }
        let mut tail = String::new();
        if let Some(pages) = &entry.pages {
            tail.push_str(", ");
            tail.push_str(pages);
        }
        Self::ensure_trailing_period(&mut tail);
        if let Some(doi) = &entry.doi {
            tail.push_str(" https://doi.org/");
            tail.push_str(doi);
        }
        spans.push(BibSpan::Plain(tail));
        spans
    }

    fn format_mla(entry: &BibEntry) -> Vec<BibSpan> {
        let mut spans = Vec::new();
        let people = if !entry.authors.is_empty() {
            &entry.authors
        } else {
            &entry.editors
        };
        let mut lead = String::new();
        if !people.is_empty() {
            match people.as_slice() {
                [one] => lead.push_str(&one.inverted_full_name()),
                [first, second] => {
                    lead.push_str(&first.inverted_full_name());
                    lead.push_str(", and ");
                    lead.push_str(&second.direct_full_name());
                }
                [first, ..] => {
                    lead.push_str(&first.inverted_full_name());
                    lead.push_str(", et al");
                }
                [] => {}
            }
            Self::ensure_trailing_period(&mut lead);
            lead.push(' ');
        }

        if entry.kind == BibEntryKind::Book {
            spans.push(BibSpan::Plain(lead));
            spans.push(BibSpan::Italic(entry.title.clone()));
            let mut tail = String::from(". ");
            if let Some(publisher) = &entry.publisher {
                tail.push_str(publisher);
                if entry.year_text().is_some() {
                    tail.push_str(", ");
                }
            }
            if let Some(year) = entry.year_text() {
                tail.push_str(&year);
            }
            Self::ensure_trailing_period(&mut tail);
            spans.push(BibSpan::Plain(tail));
            return spans;
        }

        lead.push('"');
        lead.push_str(&entry.title);
        lead.push_str(".\" ");
        spans.push(BibSpan::Plain(lead));
        if let Some(container) = &entry.container_title {
            spans.push(BibSpan::Italic(container.clone()));
        }
        let mut tail = String::new();
        if let Some(vol) = &entry.volume {
            tail.push_str(", vol. ");
            tail.push_str(vol);
        }
        if let Some(num) = &entry.number {
            tail.push_str(", no. ");
            tail.push_str(num);
        }
        if let Some(year) = entry.year_text() {
            tail.push_str(", ");
            tail.push_str(&year);
        }
        if let Some(pages) = &entry.pages {
            tail.push_str(", pp. ");
            tail.push_str(pages);
        }
        Self::ensure_trailing_period(&mut tail);
        spans.push(BibSpan::Plain(tail));
        spans
    }

    fn format_chicago(entry: &BibEntry, year_suffix: Option<char>) -> Vec<BibSpan> {
        let mut spans = Vec::new();
        let people = if !entry.authors.is_empty() {
            &entry.authors
        } else {
            &entry.editors
        };
        let mut lead = String::new();
        if !people.is_empty() {
            if people.len() == 1 {
                lead.push_str(&people[0].inverted_full_name());
            } else {
                lead.push_str(&people[0].inverted_full_name());
                for person in &people[1..people.len() - 1] {
                    lead.push_str(", ");
                    lead.push_str(&person.direct_full_name());
                }
                lead.push_str(", and ");
                lead.push_str(&people[people.len() - 1].direct_full_name());
            }
            Self::ensure_trailing_period(&mut lead);
            lead.push(' ');
        }
        if let Some(year) = entry.year_text() {
            lead.push_str(&year);
            if let Some(suffix) = year_suffix {
                lead.push(suffix);
            }
            lead.push_str(". ");
        }

        if entry.kind == BibEntryKind::Book {
            spans.push(BibSpan::Plain(lead));
            spans.push(BibSpan::Italic(entry.title.clone()));
            let mut tail = String::from(". ");
            if let Some(address) = &entry.address {
                tail.push_str(address);
                if entry.publisher.is_some() {
                    tail.push_str(": ");
                }
            }
            if let Some(publisher) = &entry.publisher {
                tail.push_str(publisher);
            }
            Self::ensure_trailing_period(&mut tail);
            spans.push(BibSpan::Plain(tail));
            return spans;
        }

        lead.push('"');
        lead.push_str(&entry.title);
        lead.push_str(".\" ");
        spans.push(BibSpan::Plain(lead));
        if let Some(container) = &entry.container_title {
            spans.push(BibSpan::Italic(container.clone()));
        }
        let mut tail = String::new();
        if let Some(vol) = &entry.volume {
            tail.push(' ');
            tail.push_str(vol);
            if let Some(num) = &entry.number {
                tail.push_str(&format!(" ({num})"));
            }
        }
        if let Some(pages) = &entry.pages {
            tail.push_str(": ");
            tail.push_str(pages);
        }
        Self::ensure_trailing_period(&mut tail);
        spans.push(BibSpan::Plain(tail));
        spans
    }

    fn format_vol_issue(volume: Option<&str>, number: Option<&str>) -> String {
        match (volume, number) {
            (Some(v), Some(n)) => format!("{v}({n})"),
            (Some(v), None) => v.to_owned(),
            (None, Some(n)) => format!("({n})"),
            (None, None) => String::new(),
        }
    }

    fn ensure_trailing_period(text: &mut String) {
        if !text.ends_with('.')
            && !text.ends_with('。')
            && !text.ends_with('?')
            && !text.ends_with('!')
        {
            text.push('.');
        }
    }
}
