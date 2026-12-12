use crate::diagnostic::Diagnostic;
use crate::frontend::{Evaluation, ExpandedBlock, ExpansionId};
use crate::module::{ModuleGraph, ModuleId};
use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
    TextProvenance,
};
use crate::syntax;
use content_control::{ContentControlContext, ListNesting};
use indexmap::IndexMap;

mod academic;
mod code;
mod content;
mod content_control;
mod font;
mod image;
mod inline;
mod math;
mod metadata;
mod numbering;
mod paragraph;
use paragraph::DiagnosticReporter;
mod settings;
mod style;
mod table;
mod textbox;
mod theme;
mod value;

use super::{
    AcademicResolver, AutoMathNumber, BaselineOffset, BaselinePosition, BibliographyBlock,
    BibliographyNumbering, BibliographySettings, Block, BlockBreakKind, BlockContentControl,
    Bookmark, BookmarkCatalog, BookmarkName, BorderSize, BorderSpace, BorderStyle, BreakClear,
    CaptionBlock, CaptionKind, CaptionKindConfig, CaptionSettings, CharSpacing, CharacterIndent,
    CharacterStyle, CharacterStyleId, CharacterStyleProperties, ChoiceItem, CiteInline,
    ColorIntent, ColumnCount, ColumnLayout, Comment, CommentAuthor, CommentCatalog, CommentRange,
    ContentControlAppearance, ContentControlKind, ContentControlLock, ContentControlProperties,
    CoreBookmarkId, CustomXmlCatalog, CustomXmlStore, CustomXmlStoreId, DataBinding, Document,
    DocumentGrid, DocumentGridType, DocumentParts, DocumentSettings, EmphasisMark, FitWidth,
    FontFamilyIntent, FontFamilyPlan, FontProperties, FontScalePercent, FontSize, HeaderFooterKind,
    HeaderFooterRegion, HeaderFooterSlot, Heading, HighlightColor, Hyperlink, HyphenationMode,
    Image, ImageAlignment, ImageSizeSpec, Inline, InlineBreakKind, InlineContentControl,
    InlineFieldIntent, InlineFieldKind, InlineImage, InlineMath, InlineSequence, InlineSymbol,
    Kerning, LanguageTag, Length, LengthUnit, LineNumberCountBy, LineNumberRestart,
    LineNumberStart, LineNumbering, LineSpacing, LineUnitSpacing, LinkTarget, ListBlock,
    ListConfig, ListEntry, ListItem, ListKind, ListStart, MathBlock, MathNumber, MathSettings,
    Metadata, Note, NoteCatalog, NoteKind, NoteReference, NumberingAlignment, NumberingCatalog,
    NumberingDefinition, NumberingFormat, NumberingId, NumberingLevelParts, NumberingLevelSpec,
    NumberingRestart, NumberingSuffix, OutlineLevel, PageMargins, PageNumberFormat,
    PageNumberStart, PageNumbering, PageOrientation, PageSetup, PageSize, PageSizePreset,
    Paragraph, ParagraphAlignment, ParagraphBorder, ParagraphBorders, ParagraphColor,
    ParagraphDirection, ParagraphFormat, ParagraphIndentation, ParagraphLineNumbering,
    ParagraphOutlineLevel, ParagraphPagination, ParagraphShading, ParagraphSpacing, ParagraphStyle,
    ParagraphStyleBase, ParagraphStyleId, ParagraphStyleProperties, ParagraphTextDirection,
    ParagraphTypography, PunctuationCompression, ReferenceMode, Revision, RevisionCatalog,
    RevisionKind, RevisionRange, RgbColor, Section, SectionBreakType, SectionFormat,
    SeqNumberFormat, ShadingPattern, SignedLength, StyleCatalog, StyleRefTarget, TabAlignment,
    TabLeader, TabStop, Table, TableAlignment, TableBorders, TableCell, TableCellBorders,
    TableCellFormat, TableCellMargins, TableCellVerticalAlignment, TableDirection, TableFormat,
    TableLayout, TableOfContentsIntent, TableRow, TableRowFormat, TableRowHeight,
    TableSectionStyle, TableStyleDefinition, TableStyleId, TableWidth, TableZebraStyle,
    TextAlignment, TextFragment, Textbox, TextboxBorder, TextboxFill, TextboxHorizontalRelativeTo,
    TextboxMargins, TextboxTextDirection, TextboxVerticalAlignment, TextboxVerticalRelativeTo,
    TextboxWrap, Theme, TocLevelRange, TocTarget, UnderlineColor, UnderlineStyle,
};

/// Typed style-name namespaces for the current compilation unit. Paragraph,
/// character, and table styles live in separate namespaces: `styles.<name>` and
/// `<alias>.styles.<name>` resolve against the kind expected by the usage context.
#[derive(Clone, Copy)]
pub(super) struct StyleNames<'a> {
    pub(super) paragraphs: &'a IndexMap<(ModuleId, String), ParagraphStyleId>,
    pub(super) characters: &'a IndexMap<(ModuleId, String), CharacterStyleId>,
    pub(super) tables: &'a IndexMap<(ModuleId, String), TableStyleId>,
    pub(super) table_definitions: &'a [TableStyleDefinition],
    pub(super) has_theme: bool,
    pub(super) graph: Option<&'a ModuleGraph>,
    pub(super) evaluation: &'a Evaluation,
    pub(super) instance: ExpansionId,
}

impl<'a> StyleNames<'a> {
    pub(super) const fn with_instance(mut self, instance: ExpansionId) -> Self {
        self.instance = instance;
        self
    }

    fn current_file_id(&self) -> u32 {
        self.evaluation.module_of(self.instance).raw()
    }

    fn scope_chain(&self) -> Vec<ModuleId> {
        self.evaluation.scope_chain(self.instance)
    }

    fn resolve_alias(&self, alias: &str) -> Option<ModuleId> {
        let graph = self.graph?;
        let scope = self.scope_chain();
        graph.resolve_alias_in_scope(&scope, alias)
    }

    pub(super) fn resolve_local_paragraph_style(
        &self,
        style_name: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let stamped = origin.with_file_id(self.current_file_id());
        let scope = self.scope_chain();
        for &mod_id in &scope {
            if let Some(id) = self.paragraphs.get(&(mod_id, style_name.to_owned())) {
                return Some(*id);
            }
            if self
                .characters
                .contains_key(&(mod_id, style_name.to_owned()))
            {
                diagnostics.push(Diagnostic::wrong_style_kind(
                    style_name,
                    "character",
                    "paragraph",
                    stamped,
                ));
                return None;
            }
            if self.tables.contains_key(&(mod_id, style_name.to_owned())) {
                diagnostics.push(Diagnostic::wrong_style_kind(
                    style_name,
                    "table",
                    "paragraph",
                    stamped,
                ));
                return None;
            }
        }
        diagnostics.push(Diagnostic::unknown_style(style_name, stamped));
        None
    }

    pub(super) fn resolve_paragraph_style(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<ParagraphStyleId>, ()> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["styles", style_name] => {
                Ok(self.resolve_local_paragraph_style(style_name, origin, diagnostics))
            }
            [alias, "styles", style_name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return Ok(None);
                };
                if let Some(id) = self.paragraphs.get(&(target_mod, (*style_name).to_owned())) {
                    Ok(Some(*id))
                } else if self
                    .characters
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "character",
                        "paragraph",
                        stamped,
                    ));
                    Ok(None)
                } else if self
                    .tables
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "table",
                        "paragraph",
                        stamped,
                    ));
                    Ok(None)
                } else {
                    diagnostics.push(Diagnostic::unknown_style(reference, stamped));
                    Ok(None)
                }
            }
            _ => Err(()),
        }
    }

    pub(super) fn resolve_character_style(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<CharacterStyleId>, ()> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["styles", style_name] => {
                let scope = self.scope_chain();
                for &mod_id in &scope {
                    if let Some(id) = self.characters.get(&(mod_id, (*style_name).to_owned())) {
                        return Ok(Some(*id));
                    }
                    if self
                        .paragraphs
                        .contains_key(&(mod_id, (*style_name).to_owned()))
                    {
                        diagnostics.push(Diagnostic::wrong_style_kind(
                            style_name,
                            "paragraph",
                            "character",
                            stamped,
                        ));
                        return Ok(None);
                    }
                    if self
                        .tables
                        .contains_key(&(mod_id, (*style_name).to_owned()))
                    {
                        diagnostics.push(Diagnostic::wrong_style_kind(
                            style_name,
                            "table",
                            "character",
                            stamped,
                        ));
                        return Ok(None);
                    }
                }
                diagnostics.push(Diagnostic::unknown_character_style(style_name, stamped));
                Ok(None)
            }
            [alias, "styles", style_name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return Ok(None);
                };
                if let Some(id) = self.characters.get(&(target_mod, (*style_name).to_owned())) {
                    Ok(Some(*id))
                } else if self
                    .paragraphs
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "paragraph",
                        "character",
                        stamped,
                    ));
                    Ok(None)
                } else if self
                    .tables
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "table",
                        "character",
                        stamped,
                    ));
                    Ok(None)
                } else {
                    diagnostics.push(Diagnostic::unknown_character_style(reference, stamped));
                    Ok(None)
                }
            }
            _ => Err(()),
        }
    }

    pub(super) fn resolve_table_style(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<&'a TableStyleDefinition>, ()> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["styles", style_name] => {
                let scope = self.scope_chain();
                for &mod_id in &scope {
                    if let Some(id) = self.tables.get(&(mod_id, (*style_name).to_owned())) {
                        return Ok(self.table_definitions.get(id.index()));
                    }
                    if self
                        .paragraphs
                        .contains_key(&(mod_id, (*style_name).to_owned()))
                    {
                        diagnostics.push(Diagnostic::wrong_style_kind(
                            style_name,
                            "paragraph",
                            "table",
                            stamped,
                        ));
                        return Ok(None);
                    }
                    if self
                        .characters
                        .contains_key(&(mod_id, (*style_name).to_owned()))
                    {
                        diagnostics.push(Diagnostic::wrong_style_kind(
                            style_name,
                            "character",
                            "table",
                            stamped,
                        ));
                        return Ok(None);
                    }
                }
                diagnostics.push(Diagnostic::unknown_table_style(style_name, stamped));
                Ok(None)
            }
            [alias, "styles", style_name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return Ok(None);
                };
                if let Some(id) = self.tables.get(&(target_mod, (*style_name).to_owned())) {
                    Ok(self.table_definitions.get(id.index()))
                } else if self
                    .paragraphs
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "paragraph",
                        "table",
                        stamped,
                    ));
                    Ok(None)
                } else if self
                    .characters
                    .contains_key(&(target_mod, (*style_name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        reference,
                        "character",
                        "table",
                        stamped,
                    ));
                    Ok(None)
                } else {
                    diagnostics.push(Diagnostic::unknown_table_style(reference, stamped));
                    Ok(None)
                }
            }
            _ => Err(()),
        }
    }
}

/// The owned style-name namespaces produced by style declaration lowering.
pub(super) struct StyleNameCatalog {
    pub(super) paragraphs: IndexMap<(ModuleId, String), ParagraphStyleId>,
    pub(super) characters: IndexMap<(ModuleId, String), CharacterStyleId>,
    pub(super) tables: IndexMap<(ModuleId, String), TableStyleId>,
    pub(super) table_definitions: Vec<TableStyleDefinition>,
}

/// Lowered reusable `page` and `doc_grid` presets keyed by declaring module and preset name.
#[derive(Default)]
pub(super) struct PresetCatalog {
    pub(super) page: IndexMap<(ModuleId, String), PageSetup>,
    pub(super) doc_grid: IndexMap<(ModuleId, String), DocumentGrid>,
}

pub(crate) struct SurfaceDesugar<'a> {
    graph: Option<&'a ModuleGraph>,
    document: syntax::Document,
    metadata: Vec<(ModuleId, syntax::Metadata)>,
    settings: Vec<(ModuleId, syntax::Settings)>,
    themes: Vec<(ModuleId, syntax::Theme)>,
    styles: Vec<(ModuleId, syntax::Style)>,
    data_stores: Vec<(ModuleId, syntax::DataStore)>,
    numberings: Vec<(ModuleId, syntax::Numbering)>,
    presets: Vec<(ModuleId, syntax::Preset)>,
    bibliographies: Vec<(ModuleId, syntax::BibliographyDecl)>,
    evaluation: Evaluation,
}

#[derive(Clone, Copy)]
enum ContentStory {
    Main,
    HeaderFooter,
    Note,
    CommentAnchor,
    CommentBody,
    TextBox,
}

struct InlineCatalogs<'a> {
    notes: &'a mut NoteCatalog,
    bookmarks: &'a mut BookmarkCatalog,
    comments: &'a mut CommentCatalog,
    revisions: &'a mut RevisionCatalog,
}

impl<'a> InlineCatalogs<'a> {
    const fn new(
        notes: &'a mut NoteCatalog,
        bookmarks: &'a mut BookmarkCatalog,
        comments: &'a mut CommentCatalog,
        revisions: &'a mut RevisionCatalog,
    ) -> Self {
        Self {
            notes,
            bookmarks,
            comments,
            revisions,
        }
    }
}

impl<'a> SurfaceDesugar<'a> {
    #[cfg(test)]
    pub(crate) fn new(
        document: syntax::Document,
        metadata: Vec<syntax::Metadata>,
        themes: Vec<syntax::Theme>,
        styles: Vec<syntax::Style>,
        data_stores: Vec<syntax::DataStore>,
    ) -> Self {
        Self {
            graph: None,
            document,
            metadata: metadata.into_iter().map(|d| (ModuleId::ROOT, d)).collect(),
            settings: Vec::new(),
            themes: themes.into_iter().map(|d| (ModuleId::ROOT, d)).collect(),
            styles: styles.into_iter().map(|d| (ModuleId::ROOT, d)).collect(),
            data_stores: data_stores
                .into_iter()
                .map(|d| (ModuleId::ROOT, d))
                .collect(),
            numberings: Vec::new(),
            presets: Vec::new(),
            bibliographies: Vec::new(),
            evaluation: Evaluation::empty(),
        }
    }

    pub(crate) fn with_modules(
        graph: &'a ModuleGraph,
        document: syntax::Document,
        evaluation: Evaluation,
    ) -> Self {
        let mut metadata = Vec::new();
        let mut settings = Vec::new();
        let mut themes = Vec::new();
        let mut styles = Vec::new();
        let mut data_stores = Vec::new();
        let mut numberings = Vec::new();
        let mut presets = Vec::new();
        let mut bibliographies = Vec::new();
        for &module_id in graph.evaluation_order() {
            let parse = graph.module(module_id).parse();
            metadata.extend(parse.metadata().map(|d| (module_id, d)));
            settings.extend(parse.settings().map(|d| (module_id, d)));
            themes.extend(parse.themes().map(|d| (module_id, d)));
            styles.extend(parse.styles().map(|d| (module_id, d)));
            data_stores.extend(parse.data_stores().map(|d| (module_id, d)));
            numberings.extend(parse.numberings().map(|d| (module_id, d)));
            presets.extend(parse.presets().map(|d| (module_id, d)));
            bibliographies.extend(parse.bibliographies().map(|d| (module_id, d)));
        }
        Self {
            graph: Some(graph),
            document,
            metadata,
            settings,
            themes,
            styles,
            data_stores,
            numberings,
            presets,
            bibliographies,
            evaluation,
        }
    }

    pub(super) fn resolve_singleton<T>(
        graph: Option<&ModuleGraph>,
        kind: &str,
        mut candidates: Vec<(ModuleId, T, SourceSpan)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<T> {
        if candidates.is_empty() {
            return None;
        }
        if candidates.len() == 1 {
            return Some(candidates.swap_remove(0).1);
        }
        let Some(graph) = graph else {
            return Some(candidates.swap_remove(0).1);
        };
        let maximal: Vec<usize> = (0..candidates.len())
            .filter(|&i| {
                !(0..candidates.len())
                    .any(|j| j != i && graph.depends_on(candidates[j].0, candidates[i].0))
            })
            .collect();
        if maximal.len() == 1 {
            return Some(candidates.swap_remove(maximal[0]).1);
        }
        let first = &candidates[maximal[0]];
        let second = &candidates[maximal[1]];
        let span = Self::root_import_span_for(graph, second.0).unwrap_or(second.2);
        diagnostics.push(Diagnostic::conflicting_imported_declaration(
            kind,
            graph.module(first.0).path(),
            graph.module(second.0).path(),
            span,
        ));
        None
    }

    fn root_import_span_for(graph: &ModuleGraph, target: ModuleId) -> Option<SourceSpan> {
        let root = graph.root();
        for (alias, &dep) in root.imports() {
            if dep == target || graph.depends_on(dep, target) {
                return root.import_span(alias);
            }
        }
        None
    }

    fn lower_presets(
        declarations: Vec<(ModuleId, syntax::Preset)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> PresetCatalog {
        let mut catalog = PresetCatalog::default();
        let mut seen_names = IndexMap::<(ModuleId, String), ()>::new();
        for (module_id, declaration) in declarations {
            let file_id = module_id.raw();
            let origin = declaration.origin().with_file_id(file_id);
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed preset declaration has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_span = SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
            let key = (module_id, name.clone());
            if seen_names.insert(key.clone(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_preset(&name, name_span));
                continue;
            }
            let Some(kind_token) = declaration.kind_token() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed preset declaration has no kind",
                    origin,
                ));
                continue;
            };
            let kind_span = SourceSpan::from_range(kind_token.text_range()).with_file_id(file_id);
            let entries: Vec<_> = declaration
                .properties()
                .map(|prop| (prop.name(), prop.value(), prop.origin()))
                .collect();
            let before = diagnostics.len();
            match kind_token.text() {
                "page" => {
                    if let Some(setup) =
                        Self::lower_page_setup_entries(entries, origin, diagnostics)
                    {
                        catalog.page.insert(key, setup);
                    }
                }
                "doc_grid" => {
                    if let Some(grid) = Self::lower_doc_grid_entries(entries, origin, diagnostics) {
                        catalog.doc_grid.insert(key, grid);
                    }
                }
                unsupported => {
                    diagnostics.push(Diagnostic::invalid_preset_kind(unsupported, kind_span));
                }
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);
        }
        catalog
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let syntax = if self.document.is_explicit() {
            DocumentSyntaxOrigin::Explicit
        } else {
            DocumentSyntaxOrigin::Implicit
        };
        let origin = self.document.origin();
        let mut diagnostics = Vec::new();
        let metadata = Self::lower_metadata(self.graph, self.metadata, &mut diagnostics);
        let theme = Self::lower_theme(self.graph, self.themes, &mut diagnostics);
        let (styles, style_names) =
            Self::lower_styles(self.graph, self.styles, theme.is_some(), &mut diagnostics);
        let (custom_xml, store_names) = Self::lower_data_stores(self.data_stores, &mut diagnostics);
        let (mut numberings, numbering_names) =
            Self::lower_numberings(self.graph, self.numberings, &mut diagnostics);
        let presets = Self::lower_presets(self.presets, &mut diagnostics);
        let style_names = StyleNames {
            paragraphs: &style_names.paragraphs,
            characters: &style_names.characters,
            tables: &style_names.tables,
            table_definitions: &style_names.table_definitions,
            has_theme: theme.is_some(),
            graph: self.graph,
            evaluation: &self.evaluation,
            instance: Evaluation::root_instance(),
        };
        let (settings, caption_settings, default_prose_style) =
            Self::lower_settings(self.graph, self.settings, style_names, &mut diagnostics);
        let (bib_db, bib_settings) =
            Self::lower_bibliographies(self.graph, self.bibliographies, &mut diagnostics);
        let mut content_controls = ContentControlContext::new(
            self.graph,
            &store_names,
            &numberings,
            &numbering_names,
            &presets,
            &caption_settings,
            default_prose_style,
            &self.evaluation,
        );
        let mut notes = NoteCatalog::new();
        let mut bookmarks = BookmarkCatalog::default();
        let mut comments = CommentCatalog::default();
        let mut revisions = RevisionCatalog::new();

        let mut expanded_top_level = Vec::new();
        for block in self.document.top_level_blocks() {
            Self::expand_block_stream(
                block,
                Evaluation::root_instance(),
                &content_controls,
                &mut expanded_top_level,
            );
        }
        let mut explicit_sections = Vec::new();
        let mut unscoped_blocks = Vec::new();
        for (block, instance) in expanded_top_level {
            match block {
                syntax::Block::Section(section) => explicit_sections.push((section, instance)),
                syntax::Block::HeaderFooter(hf) => {
                    let file_id = self.evaluation.module_of(instance).raw();
                    diagnostics.push(Diagnostic::unexpected(
                        "`@header` or `@footer` outside `@section`",
                        hf.origin().with_file_id(file_id),
                    ));
                }
                other => unscoped_blocks.push((other, instance)),
            }
        }

        if !explicit_sections.is_empty() && !unscoped_blocks.is_empty() {
            let file_id = self.evaluation.module_of(unscoped_blocks[0].1).raw();
            diagnostics.push(Diagnostic::mixed_section_content(
                unscoped_blocks[0].0.origin().with_file_id(file_id),
            ));
        }

        let mut sections = if explicit_sections.is_empty() {
            let mut lowered_blocks = Vec::new();
            for (block, instance) in unscoped_blocks {
                let prev = content_controls.replace_instance(instance);
                let before = diagnostics.len();
                let mut block_out = Self::lower_blocks(
                    [block],
                    style_names.with_instance(instance),
                    &mut content_controls,
                    InlineCatalogs::new(&mut notes, &mut bookmarks, &mut comments, &mut revisions),
                    ContentStory::Main,
                    &mut diagnostics,
                );
                ModuleGraph::stamp_diagnostics(
                    &mut diagnostics,
                    before,
                    self.evaluation.module_of(instance),
                );
                content_controls.replace_instance(prev);
                lowered_blocks.append(&mut block_out);
            }
            vec![Section::implicit(lowered_blocks, origin)]
        } else {
            explicit_sections
                .into_iter()
                .map(|(section, instance)| {
                    let prev = content_controls.replace_instance(instance);
                    let before = diagnostics.len();
                    let lowered = Self::lower_section(
                        section,
                        instance,
                        style_names.with_instance(instance),
                        &mut content_controls,
                        &mut notes,
                        &mut bookmarks,
                        &mut comments,
                        &mut revisions,
                        &mut diagnostics,
                    );
                    ModuleGraph::stamp_diagnostics(
                        &mut diagnostics,
                        before,
                        self.evaluation.module_of(instance),
                    );
                    content_controls.replace_instance(prev);
                    lowered
                })
                .collect()
        };

        let has_heading_numbering = numberings.has_heading_numbering();
        AcademicResolver::resolve(
            &mut sections,
            &mut notes,
            &mut comments,
            &mut bookmarks,
            &mut numberings,
            &caption_settings,
            &bib_settings,
            &bib_db,
            has_heading_numbering,
            &mut diagnostics,
        );

        if diagnostics.is_empty() {
            Ok(Document::new(DocumentParts {
                metadata,
                settings,
                theme,
                styles,
                numberings,
                sections,
                notes,
                bookmarks,
                comments,
                revisions,
                custom_xml,
                origin,
                syntax,
            }))
        } else {
            Err(diagnostics)
        }
    }

    fn expand_block_stream(
        block: syntax::Block,
        instance: ExpansionId,
        content_controls: &ContentControlContext<'_>,
        out: &mut Vec<(syntax::Block, ExpansionId)>,
    ) {
        match block {
            syntax::Block::If(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            syntax::Block::Match(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            syntax::Block::For(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            syntax::Block::Call(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            syntax::Block::Include(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            syntax::Block::Children(b) => {
                if let Some(expanded) = content_controls.expanded_blocks_for(instance, b.origin()) {
                    for item in expanded {
                        let (child, child_instance) = item.into_parts();
                        Self::expand_block_stream(child, child_instance, content_controls, out);
                    }
                }
            }
            concrete => out.push((concrete, instance)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_section(
        section: syntax::Section,
        section_instance: ExpansionId,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Section {
        let section_file_id = content_controls.current_file_id();
        let origin = section.origin().with_file_id(section_file_id);
        let mut page = None;
        let mut columns = None;
        let mut line_numbering = None;
        let mut break_type = None;
        let mut page_numbering = None;
        let mut doc_grid = None;
        let mut different_first_page = None;
        let mut different_first_page_origin = None;
        let mut prose_style: Option<Option<ParagraphStyleId>> = None;
        let mut page_seen = false;
        let mut columns_seen = false;
        let mut line_numbering_seen = false;
        let mut break_type_seen = false;
        let mut page_numbering_seen = false;
        let mut doc_grid_seen = false;
        let mut different_first_page_seen = false;
        let mut prose_style_seen = false;

        for argument in section.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "page" => {
                    if page_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        page_seen = true;
                        page = Self::lower_section_page(value, content_controls, diagnostics);
                    }
                }
                "columns" => {
                    if columns_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        columns_seen = true;
                        columns = Self::lower_section_columns(value, diagnostics);
                    }
                }
                "line_numbering" => {
                    if line_numbering_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        line_numbering_seen = true;
                        line_numbering = Self::lower_section_line_numbering(value, diagnostics);
                    }
                }
                "break_type" => {
                    if break_type_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        break_type_seen = true;
                        break_type = Self::lower_section_break_type(value, diagnostics);
                    }
                }
                "page_numbering" => {
                    if page_numbering_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        page_numbering_seen = true;
                        page_numbering = Self::lower_section_page_numbering(value, diagnostics);
                    }
                }
                "doc_grid" => {
                    if doc_grid_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        doc_grid_seen = true;
                        doc_grid =
                            Self::lower_section_doc_grid(value, content_controls, diagnostics);
                    }
                }
                "different_first_page" => {
                    if different_first_page_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        different_first_page_seen = true;
                        different_first_page_origin = Some(value.origin());
                        different_first_page =
                            Self::lower_section_boolean(value, "different_first_page", diagnostics);
                    }
                }
                "prose_style" => {
                    if prose_style_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            name,
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        prose_style_seen = true;
                        prose_style = Self::lower_prose_style_value(
                            value,
                            style_names.with_instance(section_instance),
                            |expected, span| {
                                Diagnostic::invalid_section_argument("prose_style", expected, span)
                            },
                            diagnostics,
                        );
                    }
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_section_argument(
                    unsupported,
                    SourceSpan::from_range(name_token.text_range()),
                )),
            }
        }
        let mut expanded_section_items = Vec::new();
        for block in section.all_blocks() {
            Self::expand_block_stream(
                block,
                section_instance,
                content_controls,
                &mut expanded_section_items,
            );
        }
        let mut occupied = [[false; 3]; 2];
        let mut regions = Vec::new();
        let mut body_blocks = Vec::new();
        let prev_section_prose =
            prose_style.map(|style| content_controls.replace_prose_style(style));
        for (item, item_instance) in expanded_section_items {
            let prev = content_controls.replace_instance(item_instance);
            let before = diagnostics.len();
            match item {
                syntax::Block::HeaderFooter(region) => {
                    if let Some(region) = Self::lower_header_footer(
                        region,
                        style_names.with_instance(item_instance),
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        diagnostics,
                    ) {
                        let (kind, slot, blocks, region_origin) = region.into_parts();
                        let kind_index = usize::from(kind == HeaderFooterKind::Footer);
                        if occupied[kind_index][slot.index()] {
                            diagnostics.push(Diagnostic::duplicate_header_footer(
                                kind.as_str(),
                                slot.as_str(),
                                region_origin,
                            ));
                        } else {
                            occupied[kind_index][slot.index()] = true;
                            regions.push(HeaderFooterRegion::new(
                                kind,
                                slot,
                                blocks,
                                region_origin,
                            ));
                        }
                    }
                }
                syntax::Block::Section(nested) => {
                    diagnostics.push(Diagnostic::unexpected(
                        "nested `@section` inside `@section`",
                        nested.origin(),
                    ));
                }
                other => {
                    let mut lowered = Self::lower_blocks(
                        [other],
                        style_names.with_instance(item_instance),
                        content_controls,
                        InlineCatalogs::new(notes, bookmarks, comments, revisions),
                        ContentStory::Main,
                        diagnostics,
                    );
                    body_blocks.append(&mut lowered);
                }
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, content_controls.current_module());
            content_controls.replace_instance(prev);
        }
        if let Some(previous) = prev_section_prose {
            content_controls.replace_prose_style(previous);
        }
        if different_first_page == Some(false) && (occupied[0][1] || occupied[1][1]) {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "different_first_page",
                "`true` or omitted when the section defines a `.first` header or footer",
                different_first_page_origin.unwrap_or(origin),
            ));
        }
        Section::explicit(
            body_blocks,
            regions,
            SectionFormat::new(
                page,
                columns,
                line_numbering,
                break_type,
                page_numbering,
                doc_grid,
                different_first_page,
            ),
            origin,
        )
    }

    fn lower_section_break_type(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<SectionBreakType> {
        let break_type = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "next_page" => Some(SectionBreakType::NextPage),
                "continuous" => Some(SectionBreakType::Continuous),
                "even_page" => Some(SectionBreakType::EvenPage),
                "odd_page" => Some(SectionBreakType::OddPage),
                _ => None,
            });
        if break_type.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "break_type",
                "`.next_page`, `.continuous`, `.even_page`, or `.odd_page`",
                expression.origin(),
            ));
        }
        break_type
    }

    fn lower_section_doc_grid(
        expression: syntax::Expression,
        content_controls: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<DocumentGrid> {
        let origin = expression.origin();
        if let Some(reference) = Self::qualified_name(&expression) {
            return content_controls.resolve_doc_grid_preset(&reference, origin, diagnostics);
        }
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "doc_grid",
                "a record with `type`, `line_pitch`, and/or `char_space`, or a `doc_grid` preset reference",
                origin,
            ));
            return None;
        };
        let entries = record
            .arguments()
            .map(|field| (field.name(), field.value(), field.origin()));
        Self::lower_doc_grid_entries(entries, origin, diagnostics)
    }

    fn lower_doc_grid_entries(
        entries: impl IntoIterator<
            Item = (
                Option<syntax::SyntaxToken>,
                Option<syntax::Expression>,
                SourceSpan,
            ),
        >,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<DocumentGrid> {
        let mut grid_type = None;
        let mut line_pitch = None;
        let mut char_space = None;
        let mut seen = IndexMap::<String, ()>::new();
        for (name_token, value, field_origin) in entries {
            let Some(name_token) = name_token else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed doc_grid field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("doc_grid.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = value else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed doc_grid field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "type" => {
                    grid_type = value.dot_variant().and_then(|token| match token.text() {
                        "default" => Some(DocumentGridType::Default),
                        "lines" => Some(DocumentGridType::Lines),
                        "lines_and_chars" => Some(DocumentGridType::LinesAndChars),
                        "snap_to_chars" => Some(DocumentGridType::SnapToChars),
                        _ => None,
                    });
                    if grid_type.is_none() {
                        diagnostics.push(Diagnostic::invalid_section_argument(
                            &qualified,
                            "`.default`, `.lines`, `.lines_and_chars`, or `.snap_to_chars`",
                            value.origin(),
                        ));
                    }
                }
                "line_pitch" => {
                    line_pitch = Self::lower_section_positive_twips(value, &qualified, diagnostics);
                }
                "char_space" => {
                    char_space = Self::lower_section_signed_i32(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        if seen.is_empty() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "doc_grid",
                "at least one of `type`, `line_pitch`, or `char_space`",
                origin,
            ));
            return None;
        }
        Some(DocumentGrid::new(grid_type, line_pitch, char_space))
    }

    fn lower_section_positive_twips(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        const EXPECTED: &str = "a positive length in `pt`, `mm`, `cm`, or `in` up to 31680 twips";
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        }
        let Some(token) = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        };
        let Some((number, unit)) = Self::split_absolute_length(token.text()) else {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        };
        let Some(twips) = Self::length_to_twips(numerator, denominator, unit) else {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        };
        if twips > 31_680 {
            diagnostics.push(Diagnostic::invalid_section_argument(name, EXPECTED, origin));
            return None;
        }
        Some(Length::new(numerator, denominator, unit))
    }

    fn lower_section_signed_i32(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<i32> {
        let origin = expression.origin();
        if expression.list().is_some() || expression.record().is_some() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "a signed 32-bit integer",
                origin,
            ));
            return None;
        }
        let value = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| {
                let raw = token.text().parse::<i64>().ok()?;
                let signed = if expression.is_negative() {
                    raw.checked_neg()?
                } else {
                    raw
                };
                i32::try_from(signed).ok()
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "a signed 32-bit integer",
                origin,
            ));
        }
        value
    }

    fn lower_section_page_numbering(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageNumbering> {
        let origin = expression.origin();
        let Some(record) = (!expression.is_negative())
            .then(|| expression.record())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page_numbering",
                "a record `{ format: .decimal|.upper_roman|.lower_roman|.upper_letter|.lower_letter, start: <nonnegative integer> }`",
                origin,
            ));
            return None;
        };
        let mut format = None;
        let mut start = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed page-numbering field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("page_numbering.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed page-numbering field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "format" => {
                    format = Self::lower_page_number_format(value, &qualified, diagnostics);
                }
                "start" => {
                    start = Self::lower_page_number_start(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        if diagnostics.len() == diagnostics_before && format.is_none() && start.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page_numbering",
                "a record with at least one of `format` or `start`",
                origin,
            ));
            return None;
        }
        Some(PageNumbering::new(format, start))
    }

    fn lower_page_number_format(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageNumberFormat> {
        let format = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "decimal" => Some(PageNumberFormat::Decimal),
                "upper_roman" => Some(PageNumberFormat::UpperRoman),
                "lower_roman" => Some(PageNumberFormat::LowerRoman),
                "upper_letter" => Some(PageNumberFormat::UpperLetter),
                "lower_letter" => Some(PageNumberFormat::LowerLetter),
                _ => None,
            });
        if format.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`.decimal`, `.upper_roman`, `.lower_roman`, `.upper_letter`, or `.lower_letter`",
                expression.origin(),
            ));
        }
        format
    }

    fn lower_page_number_start(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageNumberStart> {
        let origin = expression.origin();
        let start = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u16>().ok())
            .and_then(PageNumberStart::new);
        if start.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "an integer from 0 through 32767",
                origin,
            ));
        }
        start
    }

    fn lower_section_line_numbering(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineNumbering> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "line_numbering",
                "a record `{ count_by: <positive integer>, start: <nonnegative integer>, restart: .continuous|.page|.section, distance: .auto|<nonnegative length> }`",
                origin,
            ));
            return None;
        };
        let mut count_by = None;
        let mut start = None;
        let mut restart = None;
        let mut distance = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed line-numbering field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("line_numbering.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed line-numbering field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "count_by" => {
                    count_by = Self::lower_line_number_count_by(value, &qualified, diagnostics);
                }
                "start" => start = Self::lower_line_number_start(value, &qualified, diagnostics),
                "restart" => {
                    restart = Self::lower_line_number_restart(value, &qualified, diagnostics);
                }
                "distance" => {
                    distance = Self::lower_line_number_distance(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        Some(LineNumbering::new(
            count_by.unwrap_or_else(|| {
                LineNumberCountBy::new(1).expect("one is a valid line-number count-by")
            }),
            start.unwrap_or_else(|| {
                LineNumberStart::new(0).expect("zero is a valid line-number start")
            }),
            restart.unwrap_or(LineNumberRestart::Continuous),
            distance.flatten(),
        ))
    }

    fn lower_line_number_count_by(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineNumberCountBy> {
        let origin = expression.origin();
        let count_by = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u16>().ok())
            .and_then(LineNumberCountBy::new);
        if count_by.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "an integer from 1 through 100",
                origin,
            ));
        }
        count_by
    }

    fn lower_line_number_start(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineNumberStart> {
        let origin = expression.origin();
        let start = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u16>().ok())
            .and_then(LineNumberStart::new);
        if start.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "an integer from 0 through 32767",
                origin,
            ));
        }
        start
    }

    fn lower_line_number_restart(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineNumberRestart> {
        let origin = expression.origin();
        let restart = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "continuous" => Some(LineNumberRestart::Continuous),
                "page" => Some(LineNumberRestart::Page),
                "section" => Some(LineNumberRestart::Section),
                _ => None,
            });
        if restart.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`.continuous`, `.page`, or `.section`",
                origin,
            ));
        }
        restart
    }

    fn lower_line_number_distance(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Option<Length>> {
        let origin = expression.origin();
        if let Some(variant) = expression.dot_variant() {
            if variant.text() == "auto" {
                return Some(None);
            }
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`.auto` or a nonnegative absolute length in `pt`, `mm`, `cm`, or `in`",
                origin,
            ));
            return None;
        }
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_nonnegative_decimal(number)?;
                Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        let Some(length) = length else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`.auto` or a nonnegative absolute length in `pt`, `mm`, `cm`, or `in`",
                origin,
            ));
            return None;
        };
        Some(Some(length))
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_header_footer(
        region: syntax::HeaderFooter,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<HeaderFooterRegion> {
        let origin = region.origin();
        let kind = if region.is_header() {
            HeaderFooterKind::Header
        } else {
            HeaderFooterKind::Footer
        };
        let constructor = kind.as_str();
        let mut slot = None;
        let mut kind_seen = false;
        for argument in region.call_arguments() {
            let argument_origin = argument.origin();
            let span = if let Some(name_token) = argument.name() {
                let name = name_token.text();
                if name != "kind" {
                    diagnostics.push(Diagnostic::unsupported_header_footer_argument(
                        constructor,
                        name,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
                SourceSpan::from_range(name_token.text_range())
            } else {
                argument_origin
            };
            if kind_seen {
                diagnostics.push(Diagnostic::duplicate_header_footer_argument(
                    constructor,
                    "kind",
                    span,
                ));
                continue;
            }
            kind_seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed header/footer argument has no value",
                    argument_origin,
                ));
                continue;
            };
            slot = match value.dot_variant().as_ref().map(|token| token.text()) {
                Some("default") => Some(HeaderFooterSlot::Default),
                Some("first") => Some(HeaderFooterSlot::First),
                Some("even") => Some(HeaderFooterSlot::Even),
                _ => {
                    let found = if let Some(variant) = value.dot_variant() {
                        format!(".{}", variant.text())
                    } else {
                        value.scalar_token().map_or_else(
                            || "<non-scalar>".to_owned(),
                            |token| token.text().to_owned(),
                        )
                    };
                    diagnostics.push(Diagnostic::invalid_header_footer_argument(
                        constructor,
                        "kind",
                        &found,
                        value.origin(),
                    ));
                    None
                }
            };
        }
        if !kind_seen {
            slot = Some(HeaderFooterSlot::Default);
        }
        let previous_prose = content_controls.replace_prose_style(None);
        let blocks = Self::lower_blocks(
            region.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::HeaderFooter,
            diagnostics,
        );
        content_controls.replace_prose_style(previous_prose);
        Some(HeaderFooterRegion::new(kind, slot?, blocks, origin))
    }

    fn lower_section_page(
        expression: syntax::Expression,
        content_controls: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSetup> {
        let origin = expression.origin();
        if let Some(reference) = Self::qualified_name(&expression) {
            return content_controls.resolve_page_preset(&reference, origin, diagnostics);
        }
        let Some(record) = (!expression.is_negative())
            .then(|| expression.record())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page",
                "a page setup record or a `page` preset reference",
                origin,
            ));
            return None;
        };
        let entries = record
            .arguments()
            .map(|field| (field.name(), field.value(), field.origin()));
        Self::lower_page_setup_entries(entries, origin, diagnostics)
    }

    fn lower_page_setup_entries(
        entries: impl IntoIterator<
            Item = (
                Option<syntax::SyntaxToken>,
                Option<syntax::Expression>,
                SourceSpan,
            ),
        >,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSetup> {
        let mut size = None;
        let mut orientation = None;
        let mut orientation_origin = None;
        let mut margins = None;
        let mut header_distance = None;
        let mut footer_distance = None;
        let mut gutter = None;
        let mut mirror_margins = None;
        let mut seen = IndexMap::<String, ()>::new();

        for (name_token, value, field_origin) in entries {
            let Some(name_token) = name_token else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section page field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("page.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = value else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section page field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "size" => size = Self::lower_section_page_size(value, diagnostics),
                "orientation" => {
                    orientation_origin = Some(value.origin());
                    orientation =
                        Self::lower_section_page_orientation(value, &qualified, diagnostics);
                }
                "margin" => margins = Self::lower_section_page_margins(value, diagnostics),
                "header_distance" => {
                    header_distance =
                        Self::lower_section_page_spacing(value, &qualified, diagnostics);
                }
                "footer_distance" => {
                    footer_distance =
                        Self::lower_section_page_spacing(value, &qualified, diagnostics);
                }
                "gutter" => {
                    gutter = Self::lower_section_page_spacing(value, &qualified, diagnostics);
                }
                "mirror_margins" => {
                    mirror_margins = Self::lower_section_boolean(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }

        if !seen.contains_key("size") {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.size",
                "present as a supported preset or custom size record",
                origin,
            ));
        }
        if !seen.contains_key("margin") {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.margin",
                "present as a uniform length or four-side record",
                origin,
            ));
        }
        let (Some(size), Some(margins)) = (size, margins) else {
            return None;
        };
        if let (PageSize::Custom { width, height }, Some(orientation)) = (size, orientation) {
            let width = Self::section_length_twips(width);
            let height = Self::section_length_twips(height);
            let consistent = match orientation {
                PageOrientation::Portrait => height >= width,
                PageOrientation::Landscape => width >= height,
            };
            if !consistent {
                diagnostics.push(Diagnostic::invalid_section_argument(
                    "page.orientation",
                    "consistent with the custom page width and height",
                    orientation_origin.unwrap_or(origin),
                ));
            }
        }
        Some(PageSetup::new(
            size,
            orientation,
            margins,
            header_distance.unwrap_or_else(|| Length::new(36, 1, LengthUnit::Points)),
            footer_distance.unwrap_or_else(|| Length::new(36, 1, LengthUnit::Points)),
            gutter.unwrap_or_else(|| Length::new(0, 1, LengthUnit::Points)),
            mirror_margins,
        ))
    }

    fn lower_section_page_size(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSize> {
        let origin = expression.origin();
        let preset = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "a3" => Some(PageSizePreset::A3),
                "a4" => Some(PageSizePreset::A4),
                "a5" => Some(PageSizePreset::A5),
                "letter" => Some(PageSizePreset::Letter),
                "legal" => Some(PageSizePreset::Legal),
                "tabloid" => Some(PageSizePreset::Tabloid),
                _ => None,
            });
        if let Some(preset) = preset {
            return Some(PageSize::Preset(preset));
        }
        let Some(record) = (!expression.is_negative())
            .then(|| expression.record())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.size",
                "`.a3`, `.a4`, `.a5`, `.letter`, `.legal`, `.tabloid`, or `{ width: ..., height: ... }`",
                origin,
            ));
            return None;
        };
        let mut width = None;
        let mut height = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed custom page-size field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("page.size.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed custom page-size field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "width" => {
                    width = Self::lower_section_page_dimension(value, &qualified, diagnostics);
                }
                "height" => {
                    height = Self::lower_section_page_dimension(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        for name in ["width", "height"] {
            if !seen.contains_key(name) {
                diagnostics.push(Diagnostic::invalid_section_argument(
                    &format!("page.size.{name}"),
                    "present as a positive absolute length no greater than 22in",
                    origin,
                ));
            }
        }
        Some(PageSize::Custom {
            width: width?,
            height: height?,
        })
    }

    fn lower_section_page_orientation(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageOrientation> {
        let origin = expression.origin();
        let orientation = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "portrait" => Some(PageOrientation::Portrait),
                "landscape" => Some(PageOrientation::Landscape),
                _ => None,
            });
        if orientation.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`.portrait` or `.landscape`",
                origin,
            ));
        }
        orientation
    }

    fn lower_section_page_margins(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageMargins> {
        let origin = expression.origin();
        let record = expression.record();
        if expression.is_negative() && record.is_some() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.margin",
                "a nonnegative uniform length or four-side record",
                origin,
            ));
            return None;
        }
        let Some(record) = record else {
            return Self::lower_section_page_spacing(expression, "page.margin", diagnostics)
                .map(PageMargins::uniform);
        };
        let mut top = None;
        let mut right = None;
        let mut bottom = None;
        let mut left = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed page-margin field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("page.margin.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed page-margin field has no value",
                    field_origin,
                ));
                continue;
            };
            let target = match name {
                "top" => &mut top,
                "right" => &mut right,
                "bottom" => &mut bottom,
                "left" => &mut left,
                _ => {
                    diagnostics.push(Diagnostic::unsupported_section_argument(
                        &qualified,
                        field_origin,
                    ));
                    continue;
                }
            };
            *target = Self::lower_section_page_spacing(value, &qualified, diagnostics);
        }
        for name in ["top", "right", "bottom", "left"] {
            if !seen.contains_key(name) {
                diagnostics.push(Diagnostic::invalid_section_argument(
                    &format!("page.margin.{name}"),
                    "present as a nonnegative absolute length no greater than 22in",
                    origin,
                ));
            }
        }
        Some(PageMargins::new(top?, right?, bottom?, left?))
    }

    fn lower_section_columns(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ColumnLayout> {
        let origin = expression.origin();
        let record = expression.record();
        if expression.is_negative() && record.is_some() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "columns",
                "an integer from 1 through 45 or a column-layout record",
                origin,
            ));
            return None;
        }
        let Some(record) = record else {
            return Self::lower_section_column_count(expression, "columns", diagnostics)
                .map(ColumnLayout::count_only);
        };
        let mut count = None;
        let mut spacing = None;
        let mut separator = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section-columns field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("columns.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_section_argument(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section-columns field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "count" => {
                    count = Self::lower_section_column_count(value, &qualified, diagnostics);
                }
                "spacing" => {
                    spacing =
                        Self::lower_section_nonnegative_length(value, &qualified, diagnostics);
                }
                "separator" => {
                    separator = Self::lower_section_boolean(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        if !seen.contains_key("count") {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "columns.count",
                "present as an integer from 1 through 45",
                origin,
            ));
        }
        Some(ColumnLayout::new(count?, spacing, separator))
    }

    fn lower_section_column_count(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ColumnCount> {
        let origin = expression.origin();
        let count = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u16>().ok())
            .and_then(ColumnCount::new);
        if count.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "an integer from 1 through 45",
                origin,
            ));
        }
        count
    }

    fn lower_section_boolean(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let origin = expression.origin();
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        value
    }

    fn lower_section_page_dimension(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let value = Self::parse_section_absolute_length(expression.clone(), false, Some(31_680));
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "a positive absolute length no greater than 22in",
                expression.origin(),
            ));
        }
        value
    }

    fn lower_section_page_spacing(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let value = Self::parse_section_absolute_length(expression.clone(), true, Some(31_680));
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "a nonnegative absolute length no greater than 22in",
                expression.origin(),
            ));
        }
        value
    }

    fn lower_section_nonnegative_length(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let value = Self::parse_section_absolute_length(expression.clone(), true, None);
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                name,
                "a representable nonnegative absolute length in `pt`, `mm`, `cm`, or `in`",
                expression.origin(),
            ));
        }
        value
    }

    fn parse_section_absolute_length(
        expression: syntax::Expression,
        allow_zero: bool,
        max_twips: Option<u32>,
    ) -> Option<Length> {
        (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = if allow_zero {
                    Self::parse_nonnegative_decimal(number)?
                } else {
                    Self::parse_positive_decimal(number)?
                };
                let twips = Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                if (!allow_zero && twips == 0) || max_twips.is_some_and(|maximum| twips > maximum) {
                    return None;
                }
                Some(Length::new(numerator, denominator, unit))
            })
    }

    fn section_length_twips(length: Length) -> u32 {
        let (numerator, denominator, unit) = length.into_parts();
        Self::length_to_nonnegative_twips(numerator, denominator, unit)
            .expect("section length was validated before construction")
    }

    fn lower_blocks(
        blocks: impl IntoIterator<Item = syntax::Block>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        catalogs: InlineCatalogs<'_>,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<Block> {
        let mut lowered = Vec::new();
        for block in blocks {
            match block {
                syntax::Block::Paragraph(paragraph) => {
                    match Self::lower_explicit_paragraph(
                        paragraph,
                        style_names,
                        content_controls,
                        &mut *catalogs.notes,
                        &mut *catalogs.bookmarks,
                        &mut *catalogs.comments,
                        &mut *catalogs.revisions,
                        story,
                    ) {
                        Ok(paragraph) => lowered.push(Block::Paragraph(paragraph)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Heading(heading) => {
                    match Self::lower_heading(
                        heading,
                        style_names,
                        content_controls,
                        &mut *catalogs.notes,
                        &mut *catalogs.bookmarks,
                        &mut *catalogs.comments,
                        &mut *catalogs.revisions,
                        story,
                    ) {
                        Ok(heading) => lowered.push(Block::Heading(heading)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::List(list) => {
                    match Self::lower_list(
                        list,
                        style_names,
                        content_controls,
                        &mut *catalogs.notes,
                        &mut *catalogs.bookmarks,
                        &mut *catalogs.comments,
                        &mut *catalogs.revisions,
                        story,
                    ) {
                        Ok(list) => lowered.push(Block::List(list)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Table(table) => match Self::lower_table(
                    table,
                    style_names,
                    content_controls,
                    &mut *catalogs.notes,
                    &mut *catalogs.bookmarks,
                    &mut *catalogs.comments,
                    &mut *catalogs.revisions,
                    story,
                ) {
                    Ok(table) => lowered.push(Block::Table(table)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Image(image) => match Self::lower_image(image) {
                    Ok(image) => lowered.push(Block::Image(image)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Textbox(textbox) => {
                    if matches!(story, ContentStory::TextBox) {
                        diagnostics.push(Diagnostic::nested_textbox(textbox.origin()));
                    } else {
                        match Self::lower_textbox(
                            textbox,
                            style_names,
                            content_controls,
                            &mut *catalogs.notes,
                            &mut *catalogs.bookmarks,
                            &mut *catalogs.comments,
                            &mut *catalogs.revisions,
                            diagnostics,
                        ) {
                            Ok(textbox) => lowered.push(Block::Textbox(textbox)),
                            Err(mut errors) => diagnostics.append(&mut errors),
                        }
                    }
                }
                syntax::Block::Math(math) => {
                    match Self::lower_math_block(
                        math,
                        style_names,
                        content_controls,
                        &mut *catalogs.bookmarks,
                        story,
                    ) {
                        Ok(math_block) => lowered.push(Block::Math(math_block)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Code(code) => {
                    match Self::lower_code_block(code, style_names, content_controls) {
                        Ok(mut code_blocks) => lowered.append(&mut code_blocks),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Toc(toc) => {
                    match Self::lower_toc(toc, content_controls.caption_settings()) {
                        Ok(toc) => lowered.push(Block::TableOfContents(toc)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Caption(caption) => match Self::lower_caption(
                    caption,
                    style_names,
                    content_controls,
                    &mut *catalogs.notes,
                    &mut *catalogs.bookmarks,
                    &mut *catalogs.comments,
                    &mut *catalogs.revisions,
                    story,
                ) {
                    Ok(caption) => lowered.push(Block::Caption(caption)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Bibliography(bib) => {
                    match Self::lower_bibliography_block(bib, style_names) {
                        Ok(bib) => lowered.push(Block::Bibliography(bib)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Break(break_block) => match Self::lower_break_block(break_block) {
                    Ok((kind, origin)) => lowered.push(Block::Break { kind, origin }),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::ContentControl(control) => {
                    match Self::lower_block_content_control(
                        control,
                        style_names,
                        content_controls,
                        &mut *catalogs.notes,
                        &mut *catalogs.bookmarks,
                        &mut *catalogs.comments,
                        &mut *catalogs.revisions,
                        story,
                    ) {
                        Ok(control) => lowered.push(Block::ContentControl(control)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Section(section) => {
                    diagnostics.push(Diagnostic::unexpected(
                        "`@section` inside a block container",
                        section.origin(),
                    ));
                }
                syntax::Block::HeaderFooter(region) => {
                    diagnostics.push(Diagnostic::unexpected(
                        "`@header` or `@footer` outside `@section`",
                        region.origin(),
                    ));
                }
                syntax::Block::If(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated if expansion");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::Match(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated match expansion");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::For(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated for expansion");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::Call(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated block component call");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::Include(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated include directive");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::Children(block) => {
                    let expanded = content_controls
                        .expanded_blocks(block.origin())
                        .expect("front-end records every validated children directive");
                    for expanded_block in expanded {
                        let (expanded_block, instance) = expanded_block.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let before = diagnostics.len();
                        lowered.extend(Self::lower_blocks(
                            [expanded_block],
                            style_names.with_instance(instance),
                            content_controls,
                            InlineCatalogs::new(
                                &mut *catalogs.notes,
                                &mut *catalogs.bookmarks,
                                &mut *catalogs.comments,
                                &mut *catalogs.revisions,
                            ),
                            story,
                            diagnostics,
                        ));
                        ModuleGraph::stamp_diagnostics(
                            diagnostics,
                            before,
                            content_controls.current_module(),
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::Block::ProseScope(scope) => {
                    let scope_style =
                        Self::lower_prose_scope_argument(&scope, style_names, diagnostics);
                    let previous_prose =
                        scope_style.map(|style| content_controls.replace_prose_style(style));
                    lowered.extend(Self::lower_blocks(
                        scope.blocks(),
                        style_names,
                        content_controls,
                        InlineCatalogs::new(
                            &mut *catalogs.notes,
                            &mut *catalogs.bookmarks,
                            &mut *catalogs.comments,
                            &mut *catalogs.revisions,
                        ),
                        story,
                        diagnostics,
                    ));
                    if let Some(previous) = previous_prose {
                        content_controls.replace_prose_style(previous);
                    }
                }
                syntax::Block::Prose(paragraph) => {
                    match Self::lower_prose_paragraph(
                        paragraph,
                        style_names,
                        content_controls,
                        &mut *catalogs.notes,
                        &mut *catalogs.bookmarks,
                        &mut *catalogs.comments,
                        &mut *catalogs.revisions,
                        story,
                    ) {
                        Ok(paragraph) => lowered.push(Block::Paragraph(paragraph)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
            }
        }
        lowered
    }

    fn lower_prose_scope_argument(
        scope: &syntax::ProseScope,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Option<ParagraphStyleId>> {
        let origin = scope.origin();
        let mut style_value = None;
        let mut seen = false;
        for argument in scope.call_arguments() {
            let arg_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed prose scope argument has no value",
                    arg_origin,
                ));
                continue;
            };
            if let Some(name_token) = argument.name() {
                let name = name_token.text();
                let name_span = SourceSpan::from_range(name_token.text_range());
                if name != "style" {
                    diagnostics.push(Diagnostic::unsupported_paragraph_argument(name, name_span));
                    continue;
                }
                if seen {
                    diagnostics.push(Diagnostic::duplicate_paragraph_argument("style", name_span));
                    continue;
                }
                seen = true;
                style_value = Some(value);
            } else {
                if seen {
                    diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                        "style", arg_origin,
                    ));
                    continue;
                }
                seen = true;
                style_value = Some(value);
            }
        }
        let Some(value) = style_value else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "style",
                "a paragraph style reference such as `styles.body_cn`, or `.none`",
                origin,
            ));
            return None;
        };
        Self::lower_prose_style_value(
            value,
            style_names,
            |expected, span| Diagnostic::invalid_paragraph_argument("style", expected, span),
            diagnostics,
        )
    }

    fn lower_prose_style_value(
        value: syntax::Expression,
        style_names: StyleNames<'_>,
        make_invalid: impl Fn(&str, SourceSpan) -> Diagnostic,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Option<ParagraphStyleId>> {
        const EXPECTED: &str = "a paragraph style reference such as `styles.body_cn`, or `.none`";
        let origin = value.origin();
        if let Some(variant) = Self::dot_variant_text(&value) {
            if variant == "none" {
                return Some(None);
            }
            diagnostics.push(make_invalid(EXPECTED, origin));
            return None;
        }
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(make_invalid(EXPECTED, origin));
            return None;
        };
        if reference == "word.styles.normal" || reference == "styles.normal" {
            return Some(None);
        }
        if let Some(style_name) = reference.strip_prefix("word.styles.") {
            return style_names
                .resolve_local_paragraph_style(style_name, origin, diagnostics)
                .map(Some);
        }
        match style_names.resolve_paragraph_style(&reference, origin, diagnostics) {
            Ok(Some(id)) => Some(Some(id)),
            Ok(None) => None,
            Err(()) => {
                diagnostics.push(make_invalid(EXPECTED, origin));
                None
            }
        }
    }
}
