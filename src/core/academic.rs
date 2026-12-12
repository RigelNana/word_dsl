use indexmap::IndexMap;

use crate::bib::{
    BibDatabase, BibEntry, BibFormatter, BibSortOrder, BibSpan, CitationItem, CitationMode,
    CitationPart, CitationStyle,
};
use crate::diagnostic::Diagnostic;
use crate::source::{ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan, TextProvenance};

use super::{
    Block, Bookmark, BookmarkCatalog, BookmarkName, CommentCatalog, CoreBookmarkId, Hyperlink,
    Inline, InlineFieldIntent, InlineFieldKind, InlineSequence, Length, LengthUnit, LinkTarget,
    ListBlock, ListConfig, ListEntry, ListItem, ListItemBody, ListStart, MathNumber, NoteCatalog,
    NumberingAlignment, NumberingCatalog, NumberingDefinition, NumberingFormat,
    NumberingLevelParts, NumberingLevelSpec, NumberingSuffix, Paragraph, ParagraphAlignment,
    ParagraphBorders, ParagraphFormat, ParagraphIndentation, ParagraphPagination, ParagraphSpacing,
    ParagraphStyleId, ParagraphTypography, ReferenceMode, Section, SeqNumberFormat, SignedLength,
    TabAlignment, TabLeader, TabStop, TextFragment,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CaptionKind {
    Figure,
    Table,
    Equation,
    Custom(String),
}

impl CaptionKind {
    pub(crate) fn default_seq(&self) -> &str {
        match self {
            Self::Figure => "Figure",
            Self::Table => "Table",
            Self::Equation => "Equation",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub(crate) fn default_prefix(&self) -> String {
        match self {
            Self::Figure => "Figure ".to_owned(),
            Self::Table => "Table ".to_owned(),
            Self::Equation => "Equation ".to_owned(),
            Self::Custom(name) => format!("{name} "),
        }
    }

    pub(crate) const fn default_chapter_separator(&self) -> &'static str {
        match self {
            Self::Equation => "-",
            Self::Figure | Self::Table | Self::Custom(_) => ".",
        }
    }
}

/// Default formatting and numbering configuration for one caption kind (from `settings.captions`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct CaptionKindConfig {
    pub(crate) seq: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) separator: Option<String>,
    pub(crate) chapter_level: Option<u8>,
    pub(crate) chapter_separator: Option<String>,
    pub(crate) format: Option<SeqNumberFormat>,
    pub(crate) style: Option<ParagraphStyleId>,
    pub(crate) alignment: Option<ParagraphAlignment>,
    pub(crate) keep_with_next: Option<bool>,
}

/// Document-level defaults for figure, table, and equation numbering (`settings.captions`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct CaptionSettings {
    pub(crate) figure: CaptionKindConfig,
    pub(crate) table: CaptionKindConfig,
    pub(crate) equation: CaptionKindConfig,
}

impl CaptionSettings {
    pub(crate) fn config_for(&self, kind: &CaptionKind) -> Option<&CaptionKindConfig> {
        match kind {
            CaptionKind::Figure => Some(&self.figure),
            CaptionKind::Table => Some(&self.table),
            CaptionKind::Equation => Some(&self.equation),
            CaptionKind::Custom(_) => None,
        }
    }

    pub(crate) fn effective_figure_seq(&self) -> &str {
        self.figure.seq.as_deref().unwrap_or("Figure")
    }

    pub(crate) fn effective_table_seq(&self) -> &str {
        self.table.seq.as_deref().unwrap_or("Table")
    }
}

/// Desugared `@caption(...) [...]` block awaiting sequence counter resolution.
pub(crate) struct CaptionBlock {
    pub(crate) kind: CaptionKind,
    pub(crate) label: Option<CoreBookmarkId>,
    pub(crate) seq_override: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) separator: Option<String>,
    pub(crate) chapter_level: Option<u8>,
    pub(crate) chapter_separator: Option<String>,
    pub(crate) format: Option<SeqNumberFormat>,
    pub(crate) restart: Option<u32>,
    pub(crate) style: Option<ParagraphStyleId>,
    pub(crate) alignment: Option<ParagraphAlignment>,
    pub(crate) spacing: ParagraphSpacing,
    pub(crate) keep_with_next: Option<bool>,
    pub(crate) content: InlineSequence,
    pub(crate) origin: SourceSpan,
}

/// Configuration for `@math(number: .auto)` auto-numbered equations.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct AutoMathNumber {
    pub(crate) seq: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) chapter_level: Option<u8>,
    pub(crate) chapter_separator: Option<String>,
    pub(crate) format: Option<SeqNumberFormat>,
    pub(crate) restart: Option<u32>,
}

/// How `@bibliography` numbers entries and how `@cite` links to them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum BibliographyNumbering {
    /// Static hanging-indent paragraphs with bookmark targets and clickable `<w:hyperlink>` citations.
    #[default]
    Static,
    /// Native Word numbered list (`word/numbering.xml` `[%1]`) with live `REF <bm> \r [\t] [\h]`
    /// cross-reference fields so adding/removing entries inside Word + F9 renumbers citations live.
    NativeList,
}

impl BibliographyNumbering {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "static" => Some(Self::Static),
            "native_list" => Some(Self::NativeList),
            _ => None,
        }
    }
}

/// Document-level bibliography formatting options (from preamble `bibliography { ... }`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct BibliographySettings {
    pub(crate) style: Option<CitationStyle>,
    pub(crate) sort: Option<BibSortOrder>,
    pub(crate) superscript: Option<bool>,
    pub(crate) compress: Option<bool>,
    pub(crate) links: Option<bool>,
    pub(crate) numbering: Option<BibliographyNumbering>,
    pub(crate) numbering_origin: Option<SourceSpan>,
}

/// Desugared `@bibliography(...)` block awaiting citation ordering and expansion.
pub(crate) struct BibliographyBlock {
    pub(crate) style: Option<CitationStyle>,
    pub(crate) sort: Option<BibSortOrder>,
    pub(crate) numbering: Option<(BibliographyNumbering, SourceSpan)>,
    pub(crate) entry_style: Option<ParagraphStyleId>,
    pub(crate) hanging_indent: Option<Length>,
    pub(crate) spacing: ParagraphSpacing,
    pub(crate) include_uncited: bool,
    pub(crate) nocite: Vec<(String, SourceSpan)>,
    pub(crate) origin: SourceSpan,
}

/// Desugared inline `@cite(...)` awaiting bibliography numbering and hyperlink expansion.
pub(crate) struct CiteInline {
    pub(crate) keys: Vec<(String, SourceSpan)>,
    pub(crate) mode: Option<CitationMode>,
    pub(crate) locator: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) origin: SourceSpan,
}

/// Deterministic Core post-desugar pass that resolves captions, auto-numbered equations, raw
/// `SEQ` cached results, `@cite` numbering/compression/hyperlinks, `@bibliography` expansion,
/// and `@word.ref` cached caption/equation labels.
pub(crate) struct AcademicResolver<'a> {
    caption_settings: &'a CaptionSettings,
    bib_settings: &'a BibliographySettings,
    bib_db: &'a BibDatabase,
    has_heading_numbering: bool,
    heading_counts: [u32; 9],
    seq_counters: IndexMap<String, u32>,
    seq_reset_levels: IndexMap<String, u8>,
    cached_bookmark_labels: IndexMap<String, String>,
}

struct CitationPlan<'a> {
    style: CitationStyle,
    default_mode: CitationMode,
    compress: bool,
    links: bool,
    numbering: BibliographyNumbering,
    entries: Vec<ResolvedBibEntry<'a>>,
    by_key: IndexMap<String, usize>,
    bookmarks: IndexMap<String, (CoreBookmarkId, BookmarkName)>,
}

#[derive(Default)]
struct BibCollectionState {
    cited_order: IndexMap<String, SourceSpan>,
    has_bib_block: bool,
    block_style: Option<CitationStyle>,
    block_sort: Option<BibSortOrder>,
    block_numbering: Option<(BibliographyNumbering, SourceSpan)>,
    include_uncited: bool,
    nocite_keys: Vec<(String, SourceSpan)>,
}

struct ResolvedBibEntry<'a> {
    number: usize,
    entry: &'a BibEntry,
    year_suffix: Option<char>,
    year_label: String,
}

impl<'a> AcademicResolver<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve(
        sections: &mut [Section],
        notes: &mut NoteCatalog,
        comments: &mut CommentCatalog,
        bookmarks: &mut BookmarkCatalog,
        numberings: &mut NumberingCatalog,
        caption_settings: &'a CaptionSettings,
        bib_settings: &'a BibliographySettings,
        bib_db: &'a BibDatabase,
        has_heading_numbering: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut resolver = Self {
            caption_settings,
            bib_settings,
            bib_db,
            has_heading_numbering,
            heading_counts: [0; 9],
            seq_counters: IndexMap::new(),
            seq_reset_levels: IndexMap::new(),
            cached_bookmark_labels: IndexMap::new(),
        };

        // Phase A: Expand captions, auto-numbered math equations, and compute SEQ cached results.
        for section in sections.iter_mut() {
            resolver.resolve_captions_in_blocks(section.blocks_mut(), bookmarks);
            for region in section.regions_mut() {
                resolver.resolve_captions_in_blocks(region.blocks_mut(), bookmarks);
            }
        }
        for note in notes.notes_mut() {
            resolver.resolve_captions_in_blocks(note.blocks_mut(), bookmarks);
        }
        for comment in comments.comments_mut() {
            resolver.resolve_captions_in_blocks(comment.blocks_mut(), bookmarks);
        }

        // Phase B: Collect citations & bibliography blocks, validate keys, build numbering plan,
        // expand `@cite` and `@bibliography`.
        let mut bib_state = BibCollectionState::default();

        for section in sections.iter_mut() {
            resolver.collect_bib_info_in_blocks(section.blocks_mut(), &mut bib_state, diagnostics);
            for region in section.regions_mut() {
                resolver.collect_bib_info_in_blocks(
                    region.blocks_mut(),
                    &mut bib_state,
                    diagnostics,
                );
            }
        }
        for note in notes.notes_mut() {
            resolver.collect_bib_info_in_blocks(note.blocks_mut(), &mut bib_state, diagnostics);
        }
        for comment in comments.comments_mut() {
            resolver.collect_bib_info_in_blocks(comment.blocks_mut(), &mut bib_state, diagnostics);
        }

        if !bib_state.cited_order.is_empty() || bib_state.has_bib_block {
            let plan = resolver.build_citation_plan(&bib_state, bookmarks, diagnostics);
            for section in sections.iter_mut() {
                Self::expand_bib_in_blocks(section.blocks_mut(), &plan, numberings);
                for region in section.regions_mut() {
                    Self::expand_bib_in_blocks(region.blocks_mut(), &plan, numberings);
                }
            }
            for note in notes.notes_mut() {
                Self::expand_bib_in_blocks(note.blocks_mut(), &plan, numberings);
            }
            for comment in comments.comments_mut() {
                Self::expand_bib_in_blocks(comment.blocks_mut(), &plan, numberings);
            }
        }

        // Phase C: Backfill deterministic cached display labels on `@word.ref` fields targeting
        // caption or auto-numbered equation bookmarks.
        if !resolver.cached_bookmark_labels.is_empty() {
            for section in sections.iter_mut() {
                resolver.backfill_refs_in_blocks(section.blocks_mut());
                for region in section.regions_mut() {
                    resolver.backfill_refs_in_blocks(region.blocks_mut());
                }
            }
            for note in notes.notes_mut() {
                resolver.backfill_refs_in_blocks(note.blocks_mut());
            }
            for comment in comments.comments_mut() {
                resolver.backfill_refs_in_blocks(comment.blocks_mut());
            }
        }
    }

    fn resolve_captions_in_blocks(&mut self, blocks: &mut [Block], bookmarks: &BookmarkCatalog) {
        for block in blocks.iter_mut() {
            match block {
                Block::Heading(heading) => {
                    let level = heading.level().value();
                    self.record_heading(level);
                    self.resolve_seq_in_inlines(heading.content_mut());
                }
                Block::Paragraph(paragraph) => {
                    self.resolve_seq_in_inlines(paragraph.content_mut());
                }
                Block::List(list) => {
                    self.resolve_captions_in_list(list.entries_mut(), bookmarks);
                }
                Block::Table(table) => {
                    if let Some(header) = table.header_mut() {
                        for cell in header.cells_mut() {
                            self.resolve_captions_in_blocks(cell.blocks_mut(), bookmarks);
                        }
                    }
                    for row in table.rows_mut() {
                        for cell in row.cells_mut() {
                            self.resolve_captions_in_blocks(cell.blocks_mut(), bookmarks);
                        }
                    }
                }
                Block::Textbox(textbox) => {
                    self.resolve_captions_in_blocks(textbox.blocks_mut(), bookmarks);
                }
                Block::ContentControl(control) => {
                    self.resolve_captions_in_blocks(control.blocks_mut(), bookmarks);
                }
                Block::Math(math) => {
                    let math_origin = math.origin();
                    let label = math.label();
                    if !matches!(math.number(), MathNumber::None)
                        && math.style().is_none()
                        && let Some(default_style) = self.caption_settings.equation.style
                    {
                        math.set_style(default_style);
                    }
                    if let MathNumber::Auto(auto) = math.number_mut() {
                        let auto_spec = auto.clone();
                        let (inlines, cached_label) =
                            self.build_auto_math_number(&auto_spec, math_origin);
                        if let Some(bm_id) = label
                            && let Some(bm_name) = bookmarks.name_by_id(bm_id)
                        {
                            self.cached_bookmark_labels
                                .insert(bm_name.to_owned(), cached_label);
                        }
                        *math.number_mut() = MathNumber::Sequence(inlines);
                    }
                }
                Block::Caption(_) => {
                    // Take ownership via temporary replacement to rewrite Caption into Paragraph.
                    let placeholder = Block::Break {
                        kind: super::BlockBreakKind::Page,
                        origin: SourceSpan::empty(0),
                    };
                    let owned = std::mem::replace(block, placeholder);
                    let Block::Caption(mut caption) = owned else {
                        unreachable!();
                    };
                    self.resolve_seq_in_inlines(&mut caption.content);
                    let paragraph = self.expand_caption_block(caption, bookmarks);
                    *block = Block::Paragraph(paragraph);
                }
                Block::Image(_)
                | Block::TableOfContents(_)
                | Block::Bibliography(_)
                | Block::Break { .. } => {}
            }
        }
    }

    fn resolve_captions_in_list(&mut self, entries: &mut [ListEntry], bookmarks: &BookmarkCatalog) {
        for entry in entries {
            match entry {
                ListEntry::Item(item) => match item.body_mut() {
                    ListItemBody::Inline(seq) => self.resolve_seq_in_inlines(seq),
                    ListItemBody::Blocks(blocks) => {
                        self.resolve_captions_in_blocks(blocks, bookmarks);
                    }
                },
                ListEntry::SubList(sublist) => {
                    self.resolve_captions_in_list(sublist.entries_mut(), bookmarks);
                }
            }
        }
    }

    fn resolve_seq_in_inlines(&mut self, sequence: &mut InlineSequence) {
        for inline in sequence.items_mut() {
            match inline {
                Inline::Field(field) => {
                    if let InlineFieldKind::Seq {
                        identifier,
                        format,
                        reset_at_heading,
                        restart,
                        cached_result,
                    } = field.kind_mut()
                        && cached_result.is_none()
                    {
                        let value = self.next_seq_value(identifier, *reset_at_heading, *restart);
                        *cached_result = Some(format.format_value(value));
                    }
                }
                Inline::Strong { content, .. }
                | Inline::Emphasis { content, .. }
                | Inline::Underline { content, .. }
                | Inline::Superscript { content, .. }
                | Inline::Subscript { content, .. }
                | Inline::Strikethrough { content, .. }
                | Inline::Span { content, .. } => self.resolve_seq_in_inlines(content),
                Inline::ContentControl(c) => self.resolve_seq_in_inlines(c.content_mut()),
                Inline::Bookmark(b) => self.resolve_seq_in_inlines(b.content_mut()),
                Inline::Comment(c) => self.resolve_seq_in_inlines(c.content_mut()),
                Inline::Revision(r) => self.resolve_seq_in_inlines(r.content_mut()),
                Inline::Link(l) => self.resolve_seq_in_inlines(l.content_mut()),
                Inline::Text(_)
                | Inline::NoteReference(_)
                | Inline::Break { .. }
                | Inline::Tab { .. }
                | Inline::Symbol(_)
                | Inline::Image(_)
                | Inline::Math(_)
                | Inline::Cite(_) => {}
            }
        }
    }

    fn record_heading(&mut self, level: u8) {
        let idx = usize::from(level.saturating_sub(1));
        if idx < self.heading_counts.len() {
            self.heading_counts[idx] = self.heading_counts[idx].saturating_add(1);
            for deeper in &mut self.heading_counts[idx + 1..] {
                *deeper = 0;
            }
        }
        // Reset any SEQ counter whose heading reset level is at or below this heading level.
        for (seq_id, &reset_level) in &self.seq_reset_levels {
            if level <= reset_level
                && let Some(counter) = self.seq_counters.get_mut(seq_id)
            {
                *counter = 0;
            }
        }
    }

    fn next_seq_value(
        &mut self,
        identifier: &str,
        reset_at_heading: Option<u8>,
        restart: Option<u32>,
    ) -> u32 {
        if let Some(level) = reset_at_heading {
            self.seq_reset_levels.insert(identifier.to_owned(), level);
        }
        if let Some(start) = restart {
            self.seq_counters.insert(identifier.to_owned(), start);
            return start;
        }
        let entry = self.seq_counters.entry(identifier.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry
    }

    fn build_auto_math_number(
        &mut self,
        auto: &AutoMathNumber,
        origin: SourceSpan,
    ) -> (InlineSequence, String) {
        let cfg = &self.caption_settings.equation;
        let seq = auto
            .seq
            .clone()
            .or_else(|| cfg.seq.clone())
            .unwrap_or_else(|| "Equation".to_owned());
        let prefix = auto
            .prefix
            .clone()
            .or_else(|| cfg.prefix.clone())
            .unwrap_or_else(|| "(".to_owned());
        let suffix = auto
            .suffix
            .clone()
            .or_else(|| cfg.suffix.clone())
            .unwrap_or_else(|| ")".to_owned());
        let chapter_level = auto.chapter_level.or(cfg.chapter_level);
        let chapter_sep = auto
            .chapter_separator
            .clone()
            .or_else(|| cfg.chapter_separator.clone())
            .unwrap_or_else(|| "-".to_owned());
        let format = auto.format.or(cfg.format).unwrap_or_default();

        let seq_val = self.next_seq_value(&seq, chapter_level, auto.restart);
        let seq_str = format.format_value(seq_val);

        let mut cached = String::new();
        let mut inlines = InlineSequence::new();
        if !prefix.is_empty() {
            cached.push_str(&prefix);
            inlines.push(Self::synthetic_text(prefix, origin));
        }
        if let Some(level) = chapter_level {
            let chap_num = self.heading_counts[usize::from(level.saturating_sub(1))];
            let chap_str = chap_num.to_string();
            cached.push_str(&chap_str);
            cached.push_str(&chapter_sep);
            if self.has_heading_numbering {
                inlines.push(Inline::Field(InlineFieldIntent::new(
                    InlineFieldKind::StyleReferenceChapter {
                        level,
                        cached_result: Some(chap_str),
                    },
                    origin,
                )));
                if !chapter_sep.is_empty() {
                    inlines.push(Self::synthetic_text(chapter_sep, origin));
                }
            } else {
                inlines.push(Self::synthetic_text(
                    format!("{chap_str}{chapter_sep}"),
                    origin,
                ));
            }
        }
        cached.push_str(&seq_str);
        inlines.push(Inline::Field(InlineFieldIntent::new(
            InlineFieldKind::Seq {
                identifier: seq,
                format,
                reset_at_heading: chapter_level,
                restart: auto.restart,
                cached_result: Some(seq_str),
            },
            origin,
        )));
        if !suffix.is_empty() {
            cached.push_str(&suffix);
            inlines.push(Self::synthetic_text(suffix, origin));
        }
        (inlines, cached)
    }

    fn expand_caption_block(
        &mut self,
        caption: CaptionBlock,
        bookmarks: &BookmarkCatalog,
    ) -> Paragraph {
        let cfg = self.caption_settings.config_for(&caption.kind);
        let seq = caption
            .seq_override
            .or_else(|| cfg.and_then(|c| c.seq.clone()))
            .unwrap_or_else(|| caption.kind.default_seq().to_owned());
        let prefix = caption
            .prefix
            .or_else(|| cfg.and_then(|c| c.prefix.clone()))
            .unwrap_or_else(|| caption.kind.default_prefix());
        let suffix = caption
            .suffix
            .or_else(|| cfg.and_then(|c| c.suffix.clone()))
            .unwrap_or_default();
        let separator = caption
            .separator
            .or_else(|| cfg.and_then(|c| c.separator.clone()))
            .unwrap_or_else(|| ": ".to_owned());
        let chapter_level = caption
            .chapter_level
            .or_else(|| cfg.and_then(|c| c.chapter_level));
        let chapter_sep = caption
            .chapter_separator
            .or_else(|| cfg.and_then(|c| c.chapter_separator.clone()))
            .unwrap_or_else(|| caption.kind.default_chapter_separator().to_owned());
        let format = caption
            .format
            .or_else(|| cfg.and_then(|c| c.format))
            .unwrap_or_default();
        let style = caption.style.or_else(|| cfg.and_then(|c| c.style));
        let alignment = caption
            .alignment
            .or_else(|| cfg.and_then(|c| c.alignment))
            .or_else(|| style.is_none().then_some(ParagraphAlignment::Center));
        let keep_with_next = caption
            .keep_with_next
            .or_else(|| cfg.and_then(|c| c.keep_with_next))
            .or_else(|| (caption.kind == CaptionKind::Table).then_some(true));

        let seq_val = self.next_seq_value(&seq, chapter_level, caption.restart);
        let seq_str = format.format_value(seq_val);
        let origin = caption.origin;

        let mut cached_label = String::new();
        let mut label_inlines = InlineSequence::new();
        if !prefix.is_empty() {
            cached_label.push_str(&prefix);
            label_inlines.push(Self::synthetic_text(prefix, origin));
        }
        if let Some(level) = chapter_level {
            let chap_num = self.heading_counts[usize::from(level.saturating_sub(1))];
            let chap_str = chap_num.to_string();
            cached_label.push_str(&chap_str);
            cached_label.push_str(&chapter_sep);
            if self.has_heading_numbering {
                label_inlines.push(Inline::Field(InlineFieldIntent::new(
                    InlineFieldKind::StyleReferenceChapter {
                        level,
                        cached_result: Some(chap_str),
                    },
                    origin,
                )));
                if !chapter_sep.is_empty() {
                    label_inlines.push(Self::synthetic_text(chapter_sep, origin));
                }
            } else {
                label_inlines.push(Self::synthetic_text(
                    format!("{chap_str}{chapter_sep}"),
                    origin,
                ));
            }
        }
        cached_label.push_str(&seq_str);
        label_inlines.push(Inline::Field(InlineFieldIntent::new(
            InlineFieldKind::Seq {
                identifier: seq,
                format,
                reset_at_heading: chapter_level,
                restart: caption.restart,
                cached_result: Some(seq_str),
            },
            origin,
        )));
        if !suffix.is_empty() {
            cached_label.push_str(&suffix);
            label_inlines.push(Self::synthetic_text(suffix, origin));
        }

        let mut final_inlines = InlineSequence::new();
        if let Some(bm_id) = caption.label {
            if let Some(bm_name) = bookmarks.name_by_id(bm_id) {
                self.cached_bookmark_labels
                    .insert(bm_name.to_owned(), cached_label);
            }
            final_inlines.push(Inline::Bookmark(Bookmark::new(
                bm_id,
                label_inlines,
                origin,
            )));
        } else {
            for item in label_inlines.into_items() {
                final_inlines.push(item);
            }
        }

        if !caption.content.is_empty() {
            if !separator.is_empty() {
                final_inlines.push(Self::synthetic_text(separator, origin));
            }
            for item in caption.content.into_items() {
                final_inlines.push(item);
            }
        }

        let format = ParagraphFormat::new(
            alignment,
            None,
            None,
            None,
            ParagraphIndentation::default(),
            caption.spacing,
            ParagraphPagination::new(keep_with_next, None, None, None),
            ParagraphTypography::default(),
            ParagraphBorders::default(),
            None,
            Vec::new(),
        );
        Paragraph::new(
            final_inlines,
            style,
            format,
            origin,
            ParagraphSyntaxOrigin::Explicit,
        )
    }

    fn collect_bib_info_in_blocks(
        &self,
        blocks: &mut [Block],
        state: &mut BibCollectionState,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for block in blocks.iter_mut() {
            match block {
                Block::Paragraph(p) => {
                    self.collect_cites_in_inlines(
                        p.content_mut(),
                        &mut state.cited_order,
                        diagnostics,
                    );
                }
                Block::Heading(h) => {
                    self.collect_cites_in_inlines(
                        h.content_mut(),
                        &mut state.cited_order,
                        diagnostics,
                    );
                }
                Block::List(list) => {
                    self.collect_bib_info_in_list(list.entries_mut(), state, diagnostics);
                }
                Block::Table(table) => {
                    if let Some(header) = table.header_mut() {
                        for cell in header.cells_mut() {
                            self.collect_bib_info_in_blocks(cell.blocks_mut(), state, diagnostics);
                        }
                    }
                    for row in table.rows_mut() {
                        for cell in row.cells_mut() {
                            self.collect_bib_info_in_blocks(cell.blocks_mut(), state, diagnostics);
                        }
                    }
                }
                Block::Textbox(tb) => {
                    self.collect_bib_info_in_blocks(tb.blocks_mut(), state, diagnostics);
                }
                Block::ContentControl(cc) => {
                    self.collect_bib_info_in_blocks(cc.blocks_mut(), state, diagnostics);
                }
                Block::Bibliography(bib) => {
                    state.has_bib_block = true;
                    if state.block_style.is_none() {
                        state.block_style = bib.style;
                    }
                    if state.block_sort.is_none() {
                        state.block_sort = bib.sort;
                    }
                    if state.block_numbering.is_none() {
                        state.block_numbering = bib.numbering;
                    }
                    if bib.include_uncited {
                        state.include_uncited = true;
                    }
                    for (key, span) in &bib.nocite {
                        if self.bib_db.get(key).is_none() {
                            diagnostics.push(Diagnostic::unknown_citation_key(key, *span));
                        } else {
                            state.nocite_keys.push((key.clone(), *span));
                        }
                    }
                }
                Block::Image(_)
                | Block::Math(_)
                | Block::TableOfContents(_)
                | Block::Caption(_)
                | Block::Break { .. } => {}
            }
        }
    }

    fn collect_bib_info_in_list(
        &self,
        entries: &mut [ListEntry],
        state: &mut BibCollectionState,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for entry in entries {
            match entry {
                ListEntry::Item(item) => match item.body_mut() {
                    ListItemBody::Inline(seq) => {
                        self.collect_cites_in_inlines(seq, &mut state.cited_order, diagnostics);
                    }
                    ListItemBody::Blocks(blocks) => {
                        self.collect_bib_info_in_blocks(blocks, state, diagnostics);
                    }
                },
                ListEntry::SubList(sub) => {
                    self.collect_bib_info_in_list(sub.entries_mut(), state, diagnostics);
                }
            }
        }
    }

    fn collect_cites_in_inlines(
        &self,
        sequence: &mut InlineSequence,
        cited_order: &mut IndexMap<String, SourceSpan>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for inline in sequence.items_mut() {
            match inline {
                Inline::Cite(cite) => {
                    for (key, span) in &cite.keys {
                        if self.bib_db.get(key).is_none() {
                            diagnostics.push(Diagnostic::unknown_citation_key(key, *span));
                        } else {
                            cited_order.entry(key.clone()).or_insert(*span);
                        }
                    }
                }
                Inline::Strong { content, .. }
                | Inline::Emphasis { content, .. }
                | Inline::Underline { content, .. }
                | Inline::Superscript { content, .. }
                | Inline::Subscript { content, .. }
                | Inline::Strikethrough { content, .. }
                | Inline::Span { content, .. } => {
                    self.collect_cites_in_inlines(content, cited_order, diagnostics);
                }
                Inline::ContentControl(c) => {
                    self.collect_cites_in_inlines(c.content_mut(), cited_order, diagnostics);
                }
                Inline::Bookmark(b) => {
                    self.collect_cites_in_inlines(b.content_mut(), cited_order, diagnostics);
                }
                Inline::Comment(c) => {
                    self.collect_cites_in_inlines(c.content_mut(), cited_order, diagnostics);
                }
                Inline::Revision(r) => {
                    self.collect_cites_in_inlines(r.content_mut(), cited_order, diagnostics);
                }
                Inline::Link(l) => {
                    self.collect_cites_in_inlines(l.content_mut(), cited_order, diagnostics);
                }
                Inline::Text(_)
                | Inline::Field(_)
                | Inline::NoteReference(_)
                | Inline::Break { .. }
                | Inline::Tab { .. }
                | Inline::Symbol(_)
                | Inline::Image(_)
                | Inline::Math(_) => {}
            }
        }
    }

    fn build_citation_plan(
        &self,
        state: &BibCollectionState,
        bookmarks: &mut BookmarkCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> CitationPlan<'a> {
        let style = state
            .block_style
            .or(self.bib_settings.style)
            .unwrap_or_default();
        let sort = state
            .block_sort
            .or(self.bib_settings.sort)
            .unwrap_or_else(|| style.default_sort());
        let superscript = self
            .bib_settings
            .superscript
            .unwrap_or_else(|| style.default_superscript());
        let default_mode = if style.is_numeric() && superscript {
            CitationMode::Superscript
        } else {
            CitationMode::Inline
        };
        let compress = self.bib_settings.compress.unwrap_or(true);
        let links = self.bib_settings.links.unwrap_or(true);
        let (numbering, numbering_origin) = match state.block_numbering {
            Some((mode, span)) => (mode, span),
            None => (
                self.bib_settings.numbering.unwrap_or_default(),
                self.bib_settings
                    .numbering_origin
                    .unwrap_or_else(|| SourceSpan::empty(0)),
            ),
        };
        if numbering == BibliographyNumbering::NativeList && !style.is_numeric() {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                "numbering",
                "`.native_list` is only supported with numeric citation styles (`.gb_t_7714` or `.ieee`)",
                numbering_origin,
            ));
        }

        let mut selected = IndexMap::<String, &'a BibEntry>::new();
        for key in state.cited_order.keys() {
            if let Some(entry) = self.bib_db.get(key) {
                selected.insert(key.clone(), entry);
            }
        }
        for (key, _) in &state.nocite_keys {
            if let Some(entry) = self.bib_db.get(key) {
                selected.entry(key.clone()).or_insert(entry);
            }
        }
        if state.include_uncited {
            for entry in self.bib_db.entries() {
                selected.entry(entry.key.clone()).or_insert(entry);
            }
        }

        let mut ordered: Vec<&'a BibEntry> = match sort {
            BibSortOrder::CitationOrder => selected.into_values().collect(),
            BibSortOrder::SourceOrder => self
                .bib_db
                .entries()
                .filter(|entry| selected.contains_key(&entry.key))
                .collect(),
            BibSortOrder::AuthorYear => {
                let mut list: Vec<&'a BibEntry> = selected.into_values().collect();
                list.sort_by(|a, b| {
                    let a_key = (
                        a.primary_author_sort_key(),
                        a.date.as_ref().and_then(|d| d.year).unwrap_or(i32::MAX),
                        a.title.to_lowercase(),
                        a.key.as_str(),
                    );
                    let b_key = (
                        b.primary_author_sort_key(),
                        b.date.as_ref().and_then(|d| d.year).unwrap_or(i32::MAX),
                        b.title.to_lowercase(),
                        b.key.as_str(),
                    );
                    a_key.cmp(&b_key)
                });
                list
            }
        };

        // Compute author-year disambiguation letters (`2024a`, `2024b`) when needed.
        let mut group_counts = IndexMap::<(String, String), usize>::new();
        if !style.is_numeric() {
            for entry in &ordered {
                let year = entry.year_text().unwrap_or_default();
                if !year.is_empty() {
                    *group_counts
                        .entry((entry.short_author_citation(), year))
                        .or_insert(0) += 1;
                }
            }
        }
        let mut group_seen = IndexMap::<(String, String), usize>::new();
        let mut resolved = Vec::with_capacity(ordered.len());
        let mut by_key = IndexMap::new();
        let mut bib_bookmarks = IndexMap::new();

        for (idx, entry) in ordered.drain(..).enumerate() {
            let number = idx + 1;
            let base_year = entry.year_text().unwrap_or_default();
            let year_suffix = if !style.is_numeric() && !base_year.is_empty() {
                let group_key = (entry.short_author_citation(), base_year.clone());
                if group_counts.get(&group_key).copied().unwrap_or(0) > 1 {
                    let seen = group_seen.entry(group_key).or_insert(0);
                    let letter = char::from(b'a' + ((*seen % 26) as u8));
                    *seen += 1;
                    Some(letter)
                } else {
                    None
                }
            } else {
                None
            };
            let mut year_label = base_year;
            if let Some(suffix) = year_suffix {
                year_label.push(suffix);
            }
            by_key.insert(entry.key.clone(), idx);
            if state.has_bib_block {
                let (bm_id, bm_name) =
                    bookmarks.register_internal(&entry.key, SourceSpan::empty(0));
                bib_bookmarks.insert(entry.key.clone(), (bm_id, bm_name));
            }
            resolved.push(ResolvedBibEntry {
                number,
                entry,
                year_suffix,
                year_label,
            });
        }

        CitationPlan {
            style,
            default_mode,
            compress,
            links,
            numbering,
            entries: resolved,
            by_key,
            bookmarks: bib_bookmarks,
        }
    }

    fn expand_bib_in_blocks(
        blocks: &mut Vec<Block>,
        plan: &CitationPlan<'_>,
        numberings: &mut NumberingCatalog,
    ) {
        let mut out = Vec::with_capacity(blocks.len());
        for mut block in blocks.drain(..) {
            match &mut block {
                Block::Paragraph(p) => {
                    Self::expand_cites_in_inlines(p.content_mut(), plan);
                    out.push(block);
                }
                Block::Heading(h) => {
                    Self::expand_cites_in_inlines(h.content_mut(), plan);
                    out.push(block);
                }
                Block::List(list) => {
                    Self::expand_bib_in_list(list.entries_mut(), plan, numberings);
                    out.push(block);
                }
                Block::Table(table) => {
                    if let Some(header) = table.header_mut() {
                        for cell in header.cells_mut() {
                            Self::expand_bib_in_blocks(cell.blocks_mut(), plan, numberings);
                        }
                    }
                    for row in table.rows_mut() {
                        for cell in row.cells_mut() {
                            Self::expand_bib_in_blocks(cell.blocks_mut(), plan, numberings);
                        }
                    }
                    out.push(block);
                }
                Block::Textbox(tb) => {
                    Self::expand_bib_in_blocks(tb.blocks_mut(), plan, numberings);
                    out.push(block);
                }
                Block::ContentControl(cc) => {
                    Self::expand_bib_in_blocks(cc.blocks_mut(), plan, numberings);
                    out.push(block);
                }
                Block::Bibliography(_) => {
                    let Block::Bibliography(bib) = block else {
                        unreachable!();
                    };
                    let style = bib.style.unwrap_or(plan.style);
                    let numbering = bib.numbering.map_or(plan.numbering, |(mode, _)| mode);
                    let default_indent = if style.is_numeric() {
                        Length::new(24, 1, LengthUnit::Points)
                    } else {
                        Length::new(36, 1, LengthUnit::Points)
                    };
                    let hanging = bib.hanging_indent.unwrap_or(default_indent);
                    let (hang_num, _, _) = hanging.into_parts();
                    let use_hanging = hang_num > 0;

                    if numbering == BibliographyNumbering::NativeList && style.is_numeric() {
                        if !plan.entries.is_empty() {
                            let zero_pt = Length::new(0, 1, LengthUnit::Points);
                            let level_spec = NumberingLevelSpec::new(NumberingLevelParts {
                                format: NumberingFormat::Decimal,
                                text: "[%1]".to_owned(),
                                start: ListStart::ONE,
                                alignment: NumberingAlignment::Left,
                                suffix: Some(if use_hanging {
                                    NumberingSuffix::Tab
                                } else {
                                    NumberingSuffix::Space
                                }),
                                indent: Some(if use_hanging { hanging } else { zero_pt }),
                                hanging: Some(if use_hanging { hanging } else { zero_pt }),
                                restart: None,
                            });
                            let num_id = numberings.register_internal(NumberingDefinition::new(
                                "__dsl_bibliography".to_owned(),
                                false,
                                vec![level_spec],
                                bib.origin,
                            ));
                            let mut list_entries = Vec::with_capacity(plan.entries.len());
                            for item in &plan.entries {
                                let (_, spans) = BibFormatter::format_entry(
                                    style,
                                    item.number,
                                    item.entry,
                                    item.year_suffix,
                                );
                                let bm_id = plan.bookmarks.get(&item.entry.key).map(|(id, _)| *id);
                                let mut inlines = InlineSequence::new();
                                if let Some(bm_id) = bm_id {
                                    let mut first = true;
                                    for span in spans {
                                        if first {
                                            first = false;
                                            let mut bm_content = InlineSequence::new();
                                            Self::push_single_bib_span(
                                                &mut bm_content,
                                                span,
                                                bib.origin,
                                            );
                                            inlines.push(Inline::Bookmark(Bookmark::new(
                                                bm_id, bm_content, bib.origin,
                                            )));
                                        } else {
                                            Self::push_single_bib_span(
                                                &mut inlines,
                                                span,
                                                bib.origin,
                                            );
                                        }
                                    }
                                } else {
                                    Self::push_bib_spans(&mut inlines, spans, bib.origin);
                                }
                                let format = ParagraphFormat::new(
                                    None,
                                    None,
                                    None,
                                    None,
                                    ParagraphIndentation::default(),
                                    bib.spacing,
                                    ParagraphPagination::default(),
                                    ParagraphTypography::default(),
                                    ParagraphBorders::default(),
                                    None,
                                    Vec::new(),
                                );
                                let paragraph = Paragraph::new(
                                    inlines,
                                    bib.entry_style,
                                    format,
                                    bib.origin,
                                    ParagraphSyntaxOrigin::Explicit,
                                );
                                list_entries.push(ListEntry::Item(ListItem::blocks(
                                    vec![Block::Paragraph(paragraph)],
                                    bib.origin,
                                )));
                            }
                            out.push(Block::List(ListBlock::new(
                                ListConfig::Named {
                                    definition: num_id,
                                    start: None,
                                },
                                None,
                                list_entries,
                                bib.origin,
                                ListSyntaxOrigin::Explicit,
                            )));
                        }
                    } else {
                        for item in &plan.entries {
                            let (label_prefix, spans) = BibFormatter::format_entry(
                                style,
                                item.number,
                                item.entry,
                                item.year_suffix,
                            );
                            let bm_id = plan.bookmarks.get(&item.entry.key).map(|(id, _)| *id);
                            let mut inlines = InlineSequence::new();
                            if let Some(label) = label_prefix {
                                if let Some(bm_id) = bm_id {
                                    let mut bm_content = InlineSequence::new();
                                    bm_content.push(Self::synthetic_text(label, bib.origin));
                                    inlines.push(Inline::Bookmark(Bookmark::new(
                                        bm_id, bm_content, bib.origin,
                                    )));
                                } else {
                                    inlines.push(Self::synthetic_text(label, bib.origin));
                                }
                                if use_hanging {
                                    inlines.push(Inline::Tab { origin: bib.origin });
                                } else {
                                    inlines.push(Self::synthetic_text(" ".to_owned(), bib.origin));
                                }
                                Self::push_bib_spans(&mut inlines, spans, bib.origin);
                            } else if let Some(bm_id) = bm_id {
                                let mut first = true;
                                for span in spans {
                                    if first {
                                        first = false;
                                        let mut bm_content = InlineSequence::new();
                                        Self::push_single_bib_span(
                                            &mut bm_content,
                                            span,
                                            bib.origin,
                                        );
                                        inlines.push(Inline::Bookmark(Bookmark::new(
                                            bm_id, bm_content, bib.origin,
                                        )));
                                    } else {
                                        Self::push_single_bib_span(&mut inlines, span, bib.origin);
                                    }
                                }
                            } else {
                                Self::push_bib_spans(&mut inlines, spans, bib.origin);
                            }

                            let (indentation, tabs) = if use_hanging {
                                (
                                    ParagraphIndentation::new(
                                        Some(SignedLength::new(false, hanging)),
                                        None,
                                        None,
                                        None,
                                        None,
                                        None,
                                        Some(hanging),
                                        None,
                                    ),
                                    vec![TabStop::new(
                                        hanging,
                                        TabAlignment::Start,
                                        TabLeader::None,
                                    )],
                                )
                            } else {
                                (ParagraphIndentation::default(), Vec::new())
                            };
                            let format = ParagraphFormat::new(
                                None,
                                None,
                                None,
                                None,
                                indentation,
                                bib.spacing,
                                ParagraphPagination::default(),
                                ParagraphTypography::default(),
                                ParagraphBorders::default(),
                                None,
                                tabs,
                            );
                            out.push(Block::Paragraph(Paragraph::new(
                                inlines,
                                bib.entry_style,
                                format,
                                bib.origin,
                                ParagraphSyntaxOrigin::Explicit,
                            )));
                        }
                    }
                }
                Block::Image(_)
                | Block::Math(_)
                | Block::TableOfContents(_)
                | Block::Caption(_)
                | Block::Break { .. } => {
                    out.push(block);
                }
            }
        }
        *blocks = out;
    }

    fn expand_bib_in_list(
        entries: &mut [ListEntry],
        plan: &CitationPlan<'_>,
        numberings: &mut NumberingCatalog,
    ) {
        for entry in entries {
            match entry {
                ListEntry::Item(item) => match item.body_mut() {
                    ListItemBody::Inline(seq) => Self::expand_cites_in_inlines(seq, plan),
                    ListItemBody::Blocks(blocks) => {
                        Self::expand_bib_in_blocks(blocks, plan, numberings);
                    }
                },
                ListEntry::SubList(sub) => {
                    Self::expand_bib_in_list(sub.entries_mut(), plan, numberings);
                }
            }
        }
    }

    fn expand_cites_in_inlines(sequence: &mut InlineSequence, plan: &CitationPlan<'_>) {
        let mut rebuilt = InlineSequence::new();
        for mut inline in sequence.items_mut().drain(..) {
            match &mut inline {
                Inline::Cite(_) => {
                    let Inline::Cite(cite) = inline else {
                        unreachable!();
                    };
                    let mut items = Vec::new();
                    for (key, _) in &cite.keys {
                        if let Some(&idx) = plan.by_key.get(key) {
                            let resolved = &plan.entries[idx];
                            items.push(CitationItem {
                                key: key.clone(),
                                number: resolved.number,
                                author_label: resolved.entry.short_author_citation(),
                                year_label: resolved.year_label.clone(),
                            });
                        }
                    }
                    if items.is_empty() {
                        continue;
                    }
                    let mode = cite.mode.unwrap_or(plan.default_mode);
                    let mut rendered = InlineSequence::new();
                    let use_native_ref = plan.numbering == BibliographyNumbering::NativeList
                        && plan.style.is_numeric()
                        && !plan.bookmarks.is_empty();
                    if use_native_ref
                        && items.len() == 1
                        && cite.prefix.is_none()
                        && cite.suffix.is_none()
                        && cite.locator.is_none()
                        && let Some((_, bm_name)) = plan.bookmarks.get(&items[0].key)
                    {
                        rendered.push(Inline::Field(InlineFieldIntent::new(
                            InlineFieldKind::Reference {
                                target: bm_name.clone(),
                                mode: ReferenceMode::Number,
                                suppress_non_delimiters: false,
                                hyperlink: plan.links,
                                cached_result: Some(format!("[{}]", items[0].number)),
                            },
                            cite.origin,
                        )));
                    } else {
                        let parts = BibFormatter::format_inline_citation(
                            plan.style,
                            mode,
                            plan.compress,
                            &items,
                            cite.locator.as_deref(),
                            cite.prefix.as_deref(),
                            cite.suffix.as_deref(),
                        );
                        for part in parts {
                            match part {
                                CitationPart::Plain(text) => {
                                    rendered.push(Self::synthetic_text(text, cite.origin));
                                }
                                CitationPart::Linked { text, key } => {
                                    if use_native_ref
                                        && let Some((_, bm_name)) = plan.bookmarks.get(&key)
                                    {
                                        rendered.push(Inline::Field(InlineFieldIntent::new(
                                            InlineFieldKind::Reference {
                                                target: bm_name.clone(),
                                                mode: ReferenceMode::Number,
                                                suppress_non_delimiters: true,
                                                hyperlink: plan.links,
                                                cached_result: Some(text),
                                            },
                                            cite.origin,
                                        )));
                                    } else if plan.links
                                        && let Some((_, bm_name)) = plan.bookmarks.get(&key)
                                    {
                                        let mut link_content = InlineSequence::new();
                                        link_content.push(Self::synthetic_text(text, cite.origin));
                                        rendered.push(Inline::Link(Hyperlink::new(
                                            LinkTarget::Bookmark(bm_name.clone()),
                                            None,
                                            link_content,
                                            cite.origin,
                                        )));
                                    } else {
                                        rendered.push(Self::synthetic_text(text, cite.origin));
                                    }
                                }
                            }
                        }
                    }
                    if plan.style.is_numeric() && mode == CitationMode::Superscript {
                        rebuilt.push(Inline::Superscript {
                            content: rendered,
                            origin: cite.origin,
                        });
                    } else {
                        for piece in rendered.into_items() {
                            rebuilt.push(piece);
                        }
                    }
                }
                Inline::Strong { content, .. }
                | Inline::Emphasis { content, .. }
                | Inline::Underline { content, .. }
                | Inline::Superscript { content, .. }
                | Inline::Subscript { content, .. }
                | Inline::Strikethrough { content, .. }
                | Inline::Span { content, .. } => {
                    Self::expand_cites_in_inlines(content, plan);
                    rebuilt.push(inline);
                }
                Inline::ContentControl(c) => {
                    Self::expand_cites_in_inlines(c.content_mut(), plan);
                    rebuilt.push(inline);
                }
                Inline::Bookmark(b) => {
                    Self::expand_cites_in_inlines(b.content_mut(), plan);
                    rebuilt.push(inline);
                }
                Inline::Comment(c) => {
                    Self::expand_cites_in_inlines(c.content_mut(), plan);
                    rebuilt.push(inline);
                }
                Inline::Revision(r) => {
                    Self::expand_cites_in_inlines(r.content_mut(), plan);
                    rebuilt.push(inline);
                }
                Inline::Link(l) => {
                    Self::expand_cites_in_inlines(l.content_mut(), plan);
                    rebuilt.push(inline);
                }
                Inline::Text(_)
                | Inline::Field(_)
                | Inline::NoteReference(_)
                | Inline::Break { .. }
                | Inline::Tab { .. }
                | Inline::Symbol(_)
                | Inline::Image(_)
                | Inline::Math(_) => {
                    rebuilt.push(inline);
                }
            }
        }
        *sequence = rebuilt;
    }

    fn backfill_refs_in_blocks(&self, blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Paragraph(p) => self.backfill_refs_in_inlines(p.content_mut()),
                Block::Heading(h) => self.backfill_refs_in_inlines(h.content_mut()),
                Block::List(list) => self.backfill_refs_in_list(list.entries_mut()),
                Block::Table(table) => {
                    if let Some(header) = table.header_mut() {
                        for cell in header.cells_mut() {
                            self.backfill_refs_in_blocks(cell.blocks_mut());
                        }
                    }
                    for row in table.rows_mut() {
                        for cell in row.cells_mut() {
                            self.backfill_refs_in_blocks(cell.blocks_mut());
                        }
                    }
                }
                Block::Textbox(tb) => self.backfill_refs_in_blocks(tb.blocks_mut()),
                Block::ContentControl(cc) => self.backfill_refs_in_blocks(cc.blocks_mut()),
                Block::Image(_)
                | Block::Math(_)
                | Block::TableOfContents(_)
                | Block::Caption(_)
                | Block::Bibliography(_)
                | Block::Break { .. } => {}
            }
        }
    }

    fn backfill_refs_in_list(&self, entries: &mut [ListEntry]) {
        for entry in entries {
            match entry {
                ListEntry::Item(item) => match item.body_mut() {
                    ListItemBody::Inline(seq) => self.backfill_refs_in_inlines(seq),
                    ListItemBody::Blocks(blocks) => self.backfill_refs_in_blocks(blocks),
                },
                ListEntry::SubList(sub) => self.backfill_refs_in_list(sub.entries_mut()),
            }
        }
    }

    fn backfill_refs_in_inlines(&self, sequence: &mut InlineSequence) {
        for inline in sequence.items_mut() {
            match inline {
                Inline::Field(field) => {
                    if let InlineFieldKind::Reference {
                        target,
                        mode,
                        cached_result,
                        ..
                    } = field.kind_mut()
                        && *mode == ReferenceMode::Text
                        && cached_result.is_none()
                        && let Some(label) = self.cached_bookmark_labels.get(target.value())
                    {
                        *cached_result = Some(label.clone());
                    }
                }
                Inline::Strong { content, .. }
                | Inline::Emphasis { content, .. }
                | Inline::Underline { content, .. }
                | Inline::Superscript { content, .. }
                | Inline::Subscript { content, .. }
                | Inline::Strikethrough { content, .. }
                | Inline::Span { content, .. } => self.backfill_refs_in_inlines(content),
                Inline::ContentControl(c) => self.backfill_refs_in_inlines(c.content_mut()),
                Inline::Bookmark(b) => self.backfill_refs_in_inlines(b.content_mut()),
                Inline::Comment(c) => self.backfill_refs_in_inlines(c.content_mut()),
                Inline::Revision(r) => self.backfill_refs_in_inlines(r.content_mut()),
                Inline::Link(l) => self.backfill_refs_in_inlines(l.content_mut()),
                Inline::Text(_)
                | Inline::NoteReference(_)
                | Inline::Break { .. }
                | Inline::Tab { .. }
                | Inline::Symbol(_)
                | Inline::Image(_)
                | Inline::Math(_)
                | Inline::Cite(_) => {}
            }
        }
    }

    fn push_bib_spans(inlines: &mut InlineSequence, spans: Vec<BibSpan>, origin: SourceSpan) {
        for span in spans {
            Self::push_single_bib_span(inlines, span, origin);
        }
    }

    fn push_single_bib_span(inlines: &mut InlineSequence, span: BibSpan, origin: SourceSpan) {
        match span {
            BibSpan::Plain(text) => {
                if !text.is_empty() {
                    inlines.push(Self::synthetic_text(text, origin));
                }
            }
            BibSpan::Italic(text) => {
                if !text.is_empty() {
                    let mut inner = InlineSequence::new();
                    inner.push(Self::synthetic_text(text, origin));
                    inlines.push(Inline::Emphasis {
                        content: inner,
                        origin,
                    });
                }
            }
        }
    }

    fn synthetic_text(text: String, origin: SourceSpan) -> Inline {
        let mut provenance = TextProvenance::new();
        provenance.push(0, text.len(), origin);
        Inline::Text(TextFragment::from_source(text, provenance, origin))
    }
}
