use crate::diagnostic::Diagnostic;
use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
    TextProvenance,
};
use crate::syntax;
use indexmap::IndexMap;

use super::{
    BaselinePosition, Block, ColorIntent, ColumnCount, Document, EmphasisMark, FontFamilyIntent,
    FontProperties, FontSize, Heading, Image, Inline, InlineFieldIntent, InlineFieldKind,
    InlineSequence, LanguageTag, Length, LengthUnit, ListBlock, ListItem, ListKind, ListStart,
    Metadata, OutlineLevel, PageSetup, PageSizePreset, Paragraph, ParagraphAlignment,
    ParagraphStyle, ParagraphStyleBase, ParagraphStyleId, ParagraphStyleProperties, RgbColor,
    Section, StyleCatalog, Table, TableCell, TableOfContentsIntent, TableRow, TextFragment, Theme,
    TocLevelRange, UnderlineStyle,
};

pub(crate) struct SurfaceDesugar {
    document: syntax::Document,
    metadata: Vec<syntax::Metadata>,
    themes: Vec<syntax::Theme>,
    styles: Vec<syntax::Style>,
}

impl SurfaceDesugar {
    pub(crate) const fn new(
        document: syntax::Document,
        metadata: Vec<syntax::Metadata>,
        themes: Vec<syntax::Theme>,
        styles: Vec<syntax::Style>,
    ) -> Self {
        Self {
            document,
            metadata,
            themes,
            styles,
        }
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let syntax = if self.document.is_explicit() {
            DocumentSyntaxOrigin::Explicit
        } else {
            DocumentSyntaxOrigin::Implicit
        };
        let origin = self.document.origin();
        let mut diagnostics = Vec::new();
        let metadata = Self::lower_metadata(self.metadata, &mut diagnostics);
        let theme = Self::lower_theme(self.themes, &mut diagnostics);
        let (styles, style_names) =
            Self::lower_styles(self.styles, theme.is_some(), &mut diagnostics);
        let explicit_sections: Vec<_> = self.document.sections().collect();
        let unscoped_blocks: Vec<_> = self.document.blocks().collect();

        if !explicit_sections.is_empty() && !unscoped_blocks.is_empty() {
            diagnostics.push(Diagnostic::mixed_section_content(
                unscoped_blocks[0].origin(),
            ));
        }

        let sections = if explicit_sections.is_empty() {
            vec![Section::implicit(
                Self::lower_blocks(unscoped_blocks, &style_names, &mut diagnostics),
                origin,
            )]
        } else {
            explicit_sections
                .into_iter()
                .map(|section| Self::lower_section(section, &style_names, &mut diagnostics))
                .collect()
        };

        if diagnostics.is_empty() {
            Ok(Document::new(
                metadata, theme, styles, sections, origin, syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_section(
        section: syntax::Section,
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Section {
        let origin = section.origin();
        let mut page = None;
        let mut columns = None;
        let mut page_seen = false;
        let mut columns_seen = false;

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
                        page = Self::lower_section_page(value, diagnostics);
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
                unsupported => diagnostics.push(Diagnostic::unsupported_section_argument(
                    unsupported,
                    SourceSpan::from_range(name_token.text_range()),
                )),
            }
        }
        Section::explicit(
            Self::lower_blocks(section.blocks(), style_names, diagnostics),
            page,
            columns,
            origin,
        )
    }

    fn lower_section_page(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSetup> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page",
                "a `(size: a4, margin: length)` record",
                origin,
            ));
            return None;
        };
        let mut size = None;
        let mut margin = None;
        let mut size_seen = false;
        let mut margin_seen = false;

        for argument in record.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section page argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed section page argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "size" => {
                    if size_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            "page.size",
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        size_seen = true;
                        size = Self::lower_section_page_size(value, diagnostics);
                    }
                }
                "margin" => {
                    if margin_seen {
                        diagnostics.push(Diagnostic::duplicate_section_argument(
                            "page.margin",
                            SourceSpan::from_range(name_token.text_range()),
                        ));
                    } else {
                        margin_seen = true;
                        margin = Self::lower_section_margin(value, diagnostics);
                    }
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_section_argument(
                    &format!("page.{unsupported}"),
                    SourceSpan::from_range(name_token.text_range()),
                )),
            }
        }

        if !size_seen {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.size",
                "`a4`",
                origin,
            ));
        }
        if !margin_seen {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.margin",
                "a positive absolute length",
                origin,
            ));
        }
        size.zip(margin)
            .map(|(size, margin)| PageSetup::new(size, margin))
    }

    fn lower_section_page_size(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSizePreset> {
        let origin = expression.origin();
        let size = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "a4" => Some(PageSizePreset::A4),
                _ => None,
            });
        if size.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.size",
                "`a4`",
                origin,
            ));
        }
        size
    }

    fn lower_section_columns(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ColumnCount> {
        let origin = expression.origin();
        let columns = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u16>().ok())
            .and_then(ColumnCount::new);
        if columns.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "columns",
                "a positive integer no greater than 65535",
                origin,
            ));
        }
        columns
    }

    fn lower_section_margin(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let origin = expression.origin();
        let margin = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_positive_decimal(number)?;
                Self::length_to_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        if margin.is_none() {
            diagnostics.push(Diagnostic::invalid_section_argument(
                "page.margin",
                "a positive absolute length in `pt`, `mm`, `cm`, or `in`",
                origin,
            ));
        }
        margin
    }

    fn lower_blocks(
        blocks: impl IntoIterator<Item = syntax::Block>,
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<Block> {
        let mut lowered = Vec::new();
        for block in blocks {
            match block {
                syntax::Block::Paragraph(paragraph) => {
                    match Self::lower_explicit_paragraph(paragraph, style_names) {
                        Ok(paragraph) => lowered.push(Block::Paragraph(paragraph)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::Block::Heading(heading) => match Self::lower_heading(heading) {
                    Ok(heading) => lowered.push(Block::Heading(heading)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::List(list) => match Self::lower_list(list) {
                    Ok(list) => lowered.push(Block::List(list)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Table(table) => match Self::lower_table(table) {
                    Ok(table) => lowered.push(Block::Table(table)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Image(image) => match Self::lower_image(image) {
                    Ok(image) => lowered.push(Block::Image(image)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Toc(toc) => match Self::lower_toc(toc) {
                    Ok(toc) => lowered.push(Block::TableOfContents(toc)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::Block::Prose(paragraph) => match Self::lower_prose_paragraph(paragraph) {
                    Ok(paragraph) => lowered.push(Block::Paragraph(paragraph)),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
            }
        }
        lowered
    }
    fn lower_theme(
        declarations: Vec<syntax::Theme>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Theme> {
        let mut declarations = declarations.into_iter();
        let theme =
            declarations.next().and_then(|declaration| {
                match Self::lower_theme_declaration(declaration) {
                    Ok(theme) => Some(theme),
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        None
                    }
                }
            });
        for duplicate in declarations {
            diagnostics.push(Diagnostic::duplicate_theme(duplicate.origin()));
        }
        theme
    }

    fn lower_theme_declaration(declaration: syntax::Theme) -> Result<Theme, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut major_font = None;
        let mut minor_font = None;
        let mut primary_color = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme property has no name",
                    property_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_theme_property(name, property_origin));
                continue;
            }
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme property has no value",
                    property_origin,
                ));
                continue;
            };
            match name {
                "primary" => {
                    primary_color = Self::lower_rgb_color(value, "primary", true, &mut diagnostics);
                }
                "fonts" => {
                    Self::lower_theme_fonts(
                        value,
                        &mut major_font,
                        &mut minor_font,
                        &mut diagnostics,
                    );
                }
                unsupported => diagnostics.push(Diagnostic::invalid_theme_property(
                    unsupported,
                    "`primary` or `fonts`",
                    property_origin,
                )),
            }
        }

        if primary_color.is_none() && !seen.contains_key("primary") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "primary",
                "present as a `#RRGGBB` color",
                origin,
            ));
        }
        if major_font.is_none() && !seen.contains_key("fonts") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts",
                "present as `(major: \"...\", minor: \"...\")`",
                origin,
            ));
        }

        match (major_font, minor_font, primary_color) {
            (Some(major), Some(minor), Some(primary)) if diagnostics.is_empty() => Ok(Theme::new(
                major,
                minor,
                primary,
                RgbColor::new(0).expect("black is a valid RGB color"),
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    fn lower_theme_fonts(
        expression: syntax::Expression,
        major_font: &mut Option<TextFragment>,
        minor_font: &mut Option<TextFragment>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts",
                "`(major: \"...\", minor: \"...\")`",
                origin,
            ));
            return;
        };
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme font field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified_name = format!("fonts.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_theme_property(
                    &qualified_name,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme font field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "major" => {
                    *major_font =
                        Self::lower_theme_font_literal(value, &qualified_name, diagnostics);
                }
                "minor" => {
                    *minor_font =
                        Self::lower_theme_font_literal(value, &qualified_name, diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_theme_property(
                    &format!("fonts.{unsupported}"),
                    "`major` or `minor`",
                    field_origin,
                )),
            }
        }
        if major_font.is_none() && !seen.contains_key("major") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts.major",
                "present as a non-empty string",
                origin,
            ));
        }
        if minor_font.is_none() && !seen.contains_key("minor") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts.minor",
                "present as a non-empty string",
                origin,
            ));
        }
    }

    fn lower_theme_font_literal(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextFragment> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_theme_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        };
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::StringLiteral {
            diagnostics.push(Diagnostic::invalid_theme_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, provenance)) if !text.is_empty() => {
                Some(TextFragment::from_source(text, provenance, token_origin))
            }
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_theme_property(
                    name,
                    "a non-empty string",
                    token_origin,
                ));
                None
            }
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn lower_styles(
        declarations: Vec<syntax::Style>,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (StyleCatalog, IndexMap<String, ParagraphStyleId>) {
        let mut styles = Vec::new();
        let mut names = IndexMap::new();
        for declaration in declarations {
            let origin = declaration.origin();
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            if names.contains_key(&name) {
                diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                continue;
            }
            let Some(kind_token) = declaration.kind_token() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no kind",
                    origin,
                ));
                continue;
            };
            if kind_token.text() != "paragraph" {
                diagnostics.push(Diagnostic::unsupported_style_kind(
                    kind_token.text(),
                    SourceSpan::from_range(kind_token.text_range()),
                ));
                continue;
            }
            match Self::lower_paragraph_style(declaration, name.clone(), has_theme) {
                Ok(style) => {
                    let id = ParagraphStyleId::from_index(styles.len());
                    names.insert(name, id);
                    styles.push(style);
                }
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        (StyleCatalog::new(styles), names)
    }

    fn lower_paragraph_style(
        declaration: syntax::Style,
        name: String,
        has_theme: bool,
    ) -> Result<ParagraphStyle, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut based_on = ParagraphStyleBase::Normal;
        let mut font = FontProperties::default();
        let mut color = None;
        let mut alignment = None;
        let mut spacing_before = None;
        let mut spacing_after = None;
        let mut keep_with_next = None;
        let mut keep_together = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style property has no name",
                    property_origin,
                ));
                continue;
            };
            let property_name = name_token.text();
            if seen.insert(property_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    property_name,
                    property_origin,
                ));
                continue;
            }
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style property has no value",
                    property_origin,
                ));
                continue;
            };
            match property_name {
                "based_on" => {
                    if Self::qualified_name(&value).as_deref() == Some("word.styles.normal") {
                        based_on = ParagraphStyleBase::Normal;
                    } else {
                        diagnostics.push(Diagnostic::invalid_style_property(
                            "based_on",
                            "`word.styles.normal` in this capability slice",
                            value.origin(),
                        ));
                    }
                }
                "font" => {
                    font = Self::lower_style_font(value, has_theme, &mut diagnostics);
                }
                "color" => {
                    color = Self::lower_style_color(value, has_theme, &mut diagnostics);
                }
                "alignment" => {
                    alignment = Self::lower_style_alignment(value, &mut diagnostics);
                }
                "spacing" => {
                    let (before, after) =
                        Self::lower_style_spacing(value, &mut diagnostics);
                    spacing_before = before;
                    spacing_after = after;
                }
                "keep_with_next" => {
                    keep_with_next =
                        Self::lower_style_boolean(value, property_name, &mut diagnostics);
                }
                "keep_together" => {
                    keep_together =
                        Self::lower_style_boolean(value, property_name, &mut diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    unsupported,
                    "`based_on`, `font`, `color`, `alignment`, `spacing`, `keep_with_next`, or `keep_together`",
                    property_origin,
                )),
            }
        }

        if diagnostics.is_empty() {
            Ok(ParagraphStyle::new(
                name,
                based_on,
                ParagraphStyleProperties::new(
                    font,
                    color,
                    alignment,
                    spacing_before,
                    spacing_after,
                    keep_with_next,
                    keep_together,
                ),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_style_font(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> FontProperties {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font",
                "`(family: ..., size: ..., bold: ..., italic: ..., underline: ..., baseline: ..., strikethrough: ..., emphasis_mark: ...)`",
                origin,
            ));
            return FontProperties::default();
        };
        let mut family = None;
        let mut size = None;
        let mut bold = None;
        let mut italic = None;
        let mut underline = None;
        let mut baseline = None;
        let mut strikethrough = None;
        let mut emphasis_mark = None;
        let mut seen = IndexMap::<String, ()>::new();

        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("font.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "family" => {
                    family = Self::lower_style_font_family(value, has_theme, diagnostics);
                }
                "size" => size = Self::lower_font_size(value, diagnostics),
                "bold" => bold = Self::lower_style_boolean(value, &qualified, diagnostics),
                "italic" => italic = Self::lower_style_boolean(value, &qualified, diagnostics),
                "underline" => underline = Self::lower_underline_style(value, diagnostics),
                "baseline" => baseline = Self::lower_baseline_position(value, diagnostics),
                "strikethrough" => {
                    strikethrough = Self::lower_style_boolean(value, &qualified, diagnostics);
                }
                "emphasis_mark" => {
                    emphasis_mark = Self::lower_emphasis_mark(value, diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("font.{unsupported}"),
                    "`family`, `size`, `bold`, `italic`, `underline`, `baseline`, `strikethrough`, or `emphasis_mark`",
                    field_origin,
                )),
            }
        }
        FontProperties::new((
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
        ))
    }

    fn lower_underline_style(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<UnderlineStyle> {
        Self::lower_style_identifier(
            expression,
            "font.underline",
            "`none`, `single`, `words`, `double`, `thick`, `dotted`, `dotted_heavy`, `dash`, `dashed_heavy`, `dash_long`, `dash_long_heavy`, `dot_dash`, `dash_dot_heavy`, `dot_dot_dash`, `dash_dot_dot_heavy`, `wave`, `wavy_heavy`, or `wavy_double`",
            |value| match value {
                "none" => Some(UnderlineStyle::None),
                "single" => Some(UnderlineStyle::Single),
                "words" => Some(UnderlineStyle::Words),
                "double" => Some(UnderlineStyle::Double),
                "thick" => Some(UnderlineStyle::Thick),
                "dotted" => Some(UnderlineStyle::Dotted),
                "dotted_heavy" => Some(UnderlineStyle::DottedHeavy),
                "dash" => Some(UnderlineStyle::Dash),
                "dashed_heavy" => Some(UnderlineStyle::DashedHeavy),
                "dash_long" => Some(UnderlineStyle::DashLong),
                "dash_long_heavy" => Some(UnderlineStyle::DashLongHeavy),
                "dot_dash" => Some(UnderlineStyle::DotDash),
                "dash_dot_heavy" => Some(UnderlineStyle::DashDotHeavy),
                "dot_dot_dash" => Some(UnderlineStyle::DotDotDash),
                "dash_dot_dot_heavy" => Some(UnderlineStyle::DashDotDotHeavy),
                "wave" => Some(UnderlineStyle::Wave),
                "wavy_heavy" => Some(UnderlineStyle::WavyHeavy),
                "wavy_double" => Some(UnderlineStyle::WavyDouble),
                _ => None,
            },
            diagnostics,
        )
    }

    fn lower_baseline_position(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BaselinePosition> {
        Self::lower_style_identifier(
            expression,
            "font.baseline",
            "`normal`, `superscript`, or `subscript`",
            |value| match value {
                "normal" => Some(BaselinePosition::Normal),
                "superscript" => Some(BaselinePosition::Superscript),
                "subscript" => Some(BaselinePosition::Subscript),
                _ => None,
            },
            diagnostics,
        )
    }

    fn lower_emphasis_mark(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<EmphasisMark> {
        Self::lower_style_identifier(
            expression,
            "font.emphasis_mark",
            "`none`, `dot`, `comma`, `circle`, or `under_dot`",
            |value| match value {
                "none" => Some(EmphasisMark::None),
                "dot" => Some(EmphasisMark::Dot),
                "comma" => Some(EmphasisMark::Comma),
                "circle" => Some(EmphasisMark::Circle),
                "under_dot" => Some(EmphasisMark::UnderDot),
                _ => None,
            },
            diagnostics,
        )
    }

    fn lower_style_identifier<T>(
        expression: syntax::Expression,
        name: &str,
        expected: &str,
        parse: impl FnOnce(&str) -> Option<T>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<T> {
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| parse(token.text()));
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                expected,
                expression.origin(),
            ));
        }
        value
    }

    fn lower_style_font_family(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontFamilyIntent> {
        if let Some(reference) = Self::qualified_name(&expression) {
            let intent = match reference.as_str() {
                "theme.fonts.major" => Some(FontFamilyIntent::ThemeMajor),
                "theme.fonts.minor" => Some(FontFamilyIntent::ThemeMinor),
                _ => None,
            };
            if intent.is_some() && has_theme {
                return intent;
            }
            let expected = if intent.is_some() {
                "a theme font reference with a top-level `theme` declaration"
            } else {
                "a string, `theme.fonts.major`, or `theme.fonts.minor`"
            };
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                expected,
                expression.origin(),
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                "a non-empty string, `theme.fonts.major`, or `theme.fonts.minor`",
                expression.origin(),
            ));
            return None;
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral || expression.is_negative() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                "a non-empty string, `theme.fonts.major`, or `theme.fonts.minor`",
                expression.origin(),
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, provenance)) if !text.is_empty() => Some(FontFamilyIntent::Literal(
                TextFragment::from_source(text, provenance, token_origin),
            )),
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "font.family",
                    "a non-empty string",
                    token_origin,
                ));
                None
            }
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn lower_font_size(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontSize> {
        let origin = expression.origin();
        let size = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| token.text().strip_suffix("pt").map(str::to_owned))
            .and_then(|number| Self::parse_positive_decimal(&number))
            .and_then(|(numerator, denominator)| {
                numerator
                    .checked_mul(2)
                    .filter(|half_points| half_points % denominator == 0)
                    .and_then(|half_points| u16::try_from(half_points / denominator).ok())
            })
            .and_then(FontSize::from_half_points);
        if size.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.size",
                "a positive `pt` length exactly representable in half-points",
                origin,
            ));
        }
        size
    }

    fn lower_style_color(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ColorIntent> {
        if let Some(reference) = Self::qualified_name(&expression) {
            if reference == "theme.primary" && has_theme {
                return Some(ColorIntent::ThemePrimary);
            }
            diagnostics.push(Diagnostic::invalid_style_property(
                "color",
                if reference == "theme.primary" {
                    "`theme.primary` with a top-level `theme` declaration"
                } else {
                    "a `#RRGGBB` color or `theme.primary`"
                },
                expression.origin(),
            ));
            return None;
        }
        Self::lower_rgb_color(expression, "color", false, diagnostics).map(ColorIntent::Rgb)
    }

    fn lower_rgb_color(
        expression: syntax::Expression,
        name: &str,
        theme_property: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<RgbColor> {
        let origin = expression.origin();
        let color = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
            .and_then(|token| {
                let raw = token.text();
                (raw.len() == 7)
                    .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                    .flatten()
            })
            .and_then(RgbColor::new);
        if color.is_none() {
            let diagnostic = if theme_property {
                Diagnostic::invalid_theme_property(name, "a `#RRGGBB` color", origin)
            } else {
                Diagnostic::invalid_style_property(name, "a `#RRGGBB` color", origin)
            };
            diagnostics.push(diagnostic);
        }
        color
    }

    fn lower_style_alignment(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphAlignment> {
        let alignment = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "left" => Some(ParagraphAlignment::Left),
                "center" => Some(ParagraphAlignment::Center),
                "right" => Some(ParagraphAlignment::Right),
                "justified" => Some(ParagraphAlignment::Justified),
                _ => None,
            });
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "alignment",
                "`left`, `center`, `right`, or `justified`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_style_spacing(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Option<Length>, Option<Length>) {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "spacing",
                "`(before: <length>, after: <length>)`",
                origin,
            ));
            return (None, None);
        };
        let mut before = None;
        let mut after = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("spacing.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "before" => before = Self::lower_style_length(value, &qualified, diagnostics),
                "after" => after = Self::lower_style_length(value, &qualified, diagnostics),
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("spacing.{unsupported}"),
                    "`before` or `after`",
                    field_origin,
                )),
            }
        }
        (before, after)
    }

    fn lower_style_length(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let origin = expression.origin();
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let raw = token.text().to_owned();
                let (number, unit) = Self::split_absolute_length(&raw)?;
                let (numerator, denominator) = Self::parse_positive_decimal(number)?;
                Self::length_to_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        if length.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                "a positive absolute `pt`, `mm`, `cm`, or `in` length representable in twips",
                origin,
            ));
        }
        length
    }

    fn lower_style_boolean(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                "`true` or `false`",
                expression.origin(),
            ));
        }
        value
    }

    fn qualified_name(expression: &syntax::Expression) -> Option<String> {
        expression.qualified_name().map(|tokens| {
            tokens
                .into_iter()
                .map(|token| token.text().to_owned())
                .collect::<Vec<_>>()
                .join(".")
        })
    }

    fn lower_metadata(
        declarations: Vec<syntax::Metadata>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Metadata> {
        let mut declarations = declarations.into_iter();
        let metadata = declarations.next().and_then(|declaration| {
            match Self::lower_metadata_declaration(declaration) {
                Ok(metadata) => Some(metadata),
                Err(mut metadata_diagnostics) => {
                    diagnostics.append(&mut metadata_diagnostics);
                    None
                }
            }
        });
        for duplicate in declarations {
            diagnostics.push(Diagnostic::duplicate_metadata(duplicate.origin()));
        }
        metadata
    }

    fn lower_metadata_declaration(
        declaration: syntax::Metadata,
    ) -> Result<Metadata, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut title = None;
        let mut authors = None;
        let mut language = None;
        let mut title_seen = false;
        let mut authors_seen = false;
        let mut language_seen = false;
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed metadata property has no name",
                    property_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed metadata property has no value",
                    property_origin,
                ));
                continue;
            };
            match name {
                "title" => {
                    if title_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        title_seen = true;
                        match Self::lower_metadata_string(value, name) {
                            Ok((text, provenance, text_origin)) => {
                                title =
                                    Some(TextFragment::from_source(text, provenance, text_origin));
                            }
                            Err(diagnostic) => diagnostics.push(diagnostic),
                        }
                    }
                }
                "author" => {
                    if authors_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        authors_seen = true;
                        match Self::lower_metadata_authors(value) {
                            Ok(values) => authors = Some(values),
                            Err(mut author_diagnostics) => {
                                diagnostics.append(&mut author_diagnostics);
                            }
                        }
                    }
                }
                "language" => {
                    if language_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        language_seen = true;
                        match Self::lower_metadata_string(value, name) {
                            Ok((text, provenance, text_origin)) => {
                                if LanguageTag::is_well_formed(&text) {
                                    language = Some(LanguageTag::from_validated(
                                        text,
                                        provenance,
                                        text_origin,
                                    ));
                                } else {
                                    diagnostics.push(Diagnostic::invalid_metadata_property(
                                        name,
                                        "a well-formed BCP 47 language tag string",
                                        text_origin,
                                    ));
                                }
                            }
                            Err(diagnostic) => diagnostics.push(diagnostic),
                        }
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_metadata_property(
                    name,
                    property_origin,
                )),
            }
        }

        if diagnostics.is_empty() {
            Ok(Metadata::new(
                title,
                authors.unwrap_or_default(),
                language,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_metadata_authors(
        expression: syntax::Expression,
    ) -> Result<Vec<TextFragment>, Vec<Diagnostic>> {
        const EXPECTED: &str = "a non-empty list of non-empty strings";
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_metadata_property(
                "author", EXPECTED, origin,
            )]);
        };
        let mut authors = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            let item_origin = item.origin();
            match Self::lower_metadata_string(item, "author") {
                Ok((text, provenance, text_origin)) if !text.trim().is_empty() => {
                    authors.push(TextFragment::from_source(text, provenance, text_origin));
                }
                Ok(_) => diagnostics.push(Diagnostic::invalid_metadata_property(
                    "author",
                    EXPECTED,
                    item_origin,
                )),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if authors.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::invalid_metadata_property(
                "author",
                EXPECTED,
                list.origin(),
            ));
        }
        if diagnostics.is_empty() {
            Ok(authors)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_metadata_string(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<(String, TextProvenance, SourceSpan), Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        Ok((text, provenance, token_origin))
    }

    fn lower_heading(heading: syntax::Heading) -> Result<Heading, Vec<Diagnostic>> {
        let origin = heading.origin();
        let syntax = if heading.is_markdown() {
            HeadingSyntaxOrigin::Markdown
        } else {
            HeadingSyntaxOrigin::Explicit
        };
        let Some(level_token) = heading.level_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed heading has no level token",
                origin,
            )]);
        };
        let raw_level = level_token.text();
        let level_value = match syntax {
            HeadingSyntaxOrigin::Markdown => u8::try_from(raw_level.len()).ok(),
            HeadingSyntaxOrigin::Explicit => raw_level.parse::<u8>().ok(),
        };
        let Some(level) = level_value.and_then(OutlineLevel::new) else {
            return Err(vec![Diagnostic::invalid_heading_level(
                raw_level,
                SourceSpan::from_range(level_token.text_range()),
            )]);
        };
        let content = match heading.content() {
            Some(content) => Self::lower_inline_sequence(content)?,
            None => InlineSequence::new(),
        };
        Ok(Heading::new(level, content, origin, syntax))
    }

    fn lower_list(list: syntax::ListBlock) -> Result<ListBlock, Vec<Diagnostic>> {
        let origin = list.origin();
        let syntax = if list.is_markdown() {
            ListSyntaxOrigin::Markdown
        } else {
            ListSyntaxOrigin::Explicit
        };
        let Some(kind_token) = list.kind_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed list has no kind token",
                origin,
            )]);
        };
        let kind_span = SourceSpan::from_range(kind_token.text_range());
        let kind = match kind_token.text() {
            "-" | "unordered" => ListKind::Unordered,
            raw if syntax == ListSyntaxOrigin::Markdown
                && raw.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                ListKind::Ordered
            }
            "ordered" => ListKind::Ordered,
            raw => return Err(vec![Diagnostic::invalid_list_kind(raw, kind_span)]),
        };

        let start_token = list.start_token();
        let start = match (kind, start_token) {
            (ListKind::Unordered, Some(token)) => {
                return Err(vec![Diagnostic::invalid_unordered_list_start(
                    token.text(),
                    SourceSpan::from_range(token.text_range()),
                )]);
            }
            (ListKind::Unordered, None) | (ListKind::Ordered, None) => ListStart::ONE,
            (ListKind::Ordered, Some(token)) => {
                let raw = token.text();
                let value = raw.parse::<u32>().ok().and_then(ListStart::new);
                let Some(value) = value else {
                    return Err(vec![Diagnostic::invalid_list_start(
                        raw,
                        SourceSpan::from_range(token.text_range()),
                    )]);
                };
                value
            }
        };

        let mut items = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            let content = match item.content() {
                Some(content) => match Self::lower_inline_sequence(content) {
                    Ok(content) => content,
                    Err(mut inline_diagnostics) => {
                        diagnostics.append(&mut inline_diagnostics);
                        continue;
                    }
                },
                None => InlineSequence::new(),
            };
            items.push(ListItem::new(content, item.origin()));
        }
        if diagnostics.is_empty() {
            Ok(ListBlock::new(kind, start, items, origin, syntax))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_explicit_paragraph(
        paragraph: syntax::Paragraph,
        style_names: &IndexMap<String, ParagraphStyleId>,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let style =
            Self::lower_paragraph_style_reference(&paragraph, style_names, &mut diagnostics);
        let content = match paragraph.content() {
            Some(content) => match Self::lower_inline_sequence(content) {
                Ok(content) => content,
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    InlineSequence::new()
                }
            },
            None => InlineSequence::new(),
        };
        if diagnostics.is_empty() {
            Ok(Paragraph::new(
                content,
                style,
                paragraph.origin(),
                ParagraphSyntaxOrigin::Explicit,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_paragraph_style_reference(
        paragraph: &syntax::Paragraph,
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let mut style = None;
        let mut style_seen = false;
        for argument in paragraph.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed paragraph argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed paragraph argument has no value",
                    argument_origin,
                ));
                continue;
            };
            if name != "style" {
                diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("paragraph.{name}"),
                    "the supported paragraph argument `style`",
                    argument_origin,
                ));
                continue;
            }
            if style_seen {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    "paragraph.style",
                    argument_origin,
                ));
                continue;
            }
            style_seen = true;
            let Some(reference) = Self::qualified_name(&value) else {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "paragraph.style",
                    "a typed style reference such as `styles.body`",
                    value.origin(),
                ));
                continue;
            };
            let Some(style_name) = reference
                .strip_prefix("styles.")
                .or_else(|| reference.strip_prefix("word.styles."))
            else {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "paragraph.style",
                    "a typed style reference such as `styles.body`",
                    value.origin(),
                ));
                continue;
            };
            if style_name == "normal" {
                style = None;
            } else if let Some(id) = style_names.get(style_name) {
                style = Some(*id);
            } else {
                diagnostics.push(Diagnostic::unknown_style(style_name, value.origin()));
            }
        }
        style
    }
    fn lower_toc(toc: syntax::Toc) -> Result<TableOfContentsIntent, Vec<Diagnostic>> {
        const CONSTRUCTOR: &str = "word.toc";

        let origin = toc.origin();
        let mut levels = None;
        let mut include_page_numbers = None;
        let mut hyperlinks = None;
        let mut levels_seen = false;
        let mut include_page_numbers_seen = false;
        let mut hyperlinks_seen = false;
        let mut diagnostics = Vec::new();

        for argument in toc.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "levels" => {
                    if levels_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    levels_seen = true;
                    match Self::lower_toc_levels(value) {
                        Ok(value) => levels = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "include_page_numbers" => {
                    if include_page_numbers_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    include_page_numbers_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => include_page_numbers = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "hyperlinks" => {
                    if hyperlinks_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    hyperlinks_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => hyperlinks = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_field_argument(
                    CONSTRUCTOR,
                    name,
                    argument_origin,
                )),
            }
        }

        if !levels_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "levels",
                origin,
            ));
        }
        if !include_page_numbers_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "include_page_numbers",
                origin,
            ));
        }
        if !hyperlinks_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "hyperlinks",
                origin,
            ));
        }

        if diagnostics.is_empty() {
            Ok(TableOfContentsIntent::new(
                levels.expect("validated field has levels"),
                include_page_numbers.expect("validated field has page-number option"),
                hyperlinks.expect("validated field has hyperlink option"),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_toc_levels(expression: syntax::Expression) -> Result<TocLevelRange, Diagnostic> {
        const EXPECTED: &str = "an inclusive heading range from `1..=1` through `1..=9`";
        let origin = expression.origin();
        let Some(range) = expression.integer_range() else {
            return Err(Diagnostic::invalid_field_argument(
                "word.toc", "levels", EXPECTED, origin,
            ));
        };
        let Some((start, end)) = range.bounds() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field range has no bounds",
                range.origin(),
            ));
        };
        let levels = start
            .text()
            .parse::<u8>()
            .ok()
            .zip(end.text().parse::<u8>().ok())
            .and_then(|(start, end)| TocLevelRange::new(start, end));
        levels.ok_or_else(|| {
            Diagnostic::invalid_field_argument("word.toc", "levels", EXPECTED, origin)
        })
    }

    fn lower_field_boolean(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
    ) -> Result<bool, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() {
            return Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            ));
        }
        match expression.scalar_token().as_ref().map(|token| token.text()) {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            )),
        }
    }
    fn lower_table(table: syntax::Table) -> Result<Table, Vec<Diagnostic>> {
        let origin = table.origin();
        let mut columns = None;
        let mut header = None;
        let mut rows = None;
        let mut diagnostics = Vec::new();

        for argument in table.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "columns" => &mut columns,
                "header" => &mut header,
                "rows" => &mut rows,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let parsed_columns = match columns {
            Some(value) => match Self::lower_table_columns(value) {
                Ok(columns) => Some(columns),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("columns", origin));
                None
            }
        };
        let column_count = parsed_columns.as_ref().map(Vec::len);

        let parsed_header = match header {
            Some(value) => match Self::lower_table_row(value, "header", column_count) {
                Ok(row) => Some(row),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => None,
        };

        let parsed_rows = match rows {
            Some(value) => match Self::lower_table_rows(value, column_count) {
                Ok(rows) => Some(rows),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("rows", origin));
                None
            }
        };

        match (parsed_columns, parsed_rows, diagnostics.is_empty()) {
            (Some(columns), Some(rows), true) => {
                Ok(Table::new(columns, parsed_header, rows, origin))
            }
            _ => Err(diagnostics),
        }
    }

    fn lower_image(image: syntax::Image) -> Result<Image, Vec<Diagnostic>> {
        let origin = image.origin();
        let mut source = None;
        let mut size = None;
        let mut alt = None;
        let mut diagnostics = Vec::new();

        for argument in image.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "source" => &mut source,
                "size" => &mut size,
                "alt" => &mut alt,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_image_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_image_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let parsed_source = match source {
            Some(value) => match Self::lower_image_string(value, "source") {
                Ok(value) if value.0.is_empty() => {
                    diagnostics.push(Diagnostic::invalid_image_argument(
                        "source",
                        "a non-empty string",
                        value.2,
                    ));
                    None
                }
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("source", origin));
                None
            }
        };
        let parsed_size = match size {
            Some(value) => match Self::lower_image_size(value) {
                Ok(value) => Some(value),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("size", origin));
                None
            }
        };
        let parsed_alt = match alt {
            Some(value) => match Self::lower_image_string(value, "alt") {
                Ok((text, provenance, token_origin)) => {
                    Some(TextFragment::from_source(text, provenance, token_origin))
                }
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("alt", origin));
                None
            }
        };

        match (
            parsed_source,
            parsed_size,
            parsed_alt,
            diagnostics.is_empty(),
        ) {
            (Some((source, _, source_origin)), Some((width, height)), Some(alt_text), true) => Ok(
                Image::new(source, source_origin, width, height, alt_text, origin),
            ),
            _ => Err(diagnostics),
        }
    }

    fn lower_image_string(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<(String, TextProvenance, SourceSpan), Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        Ok((text, provenance, token_origin))
    }

    fn lower_image_size(
        expression: syntax::Expression,
    ) -> Result<(Length, Length), Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            return Err(vec![Diagnostic::invalid_image_argument(
                "size",
                "a `(width: length, height: length)` record",
                origin,
            )]);
        };
        let mut width = None;
        let mut height = None;
        let mut diagnostics = Vec::new();
        for argument in record.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image size entry has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image size entry has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "width" => &mut width,
                "height" => &mut height,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_image_argument(
                        &format!("size.{unsupported}"),
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_image_argument(
                    &format!("size.{name}"),
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }
        let width = match width {
            Some(value) => match Self::lower_image_dimension(value, "width") {
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument(
                    "size.width",
                    record.origin(),
                ));
                None
            }
        };
        let height = match height {
            Some(value) => match Self::lower_image_dimension(value, "height") {
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument(
                    "size.height",
                    record.origin(),
                ));
                None
            }
        };
        match (width, height, diagnostics.is_empty()) {
            (Some(width), Some(height), true) => Ok((width, height)),
            _ => Err(diagnostics),
        }
    }

    fn lower_image_dimension(
        expression: syntax::Expression,
        dimension: &str,
    ) -> Result<Length, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_image_size(
                dimension,
                "<non-scalar>",
                origin,
            ));
        };
        let raw = token.text();
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::LengthLiteral {
            let found = if expression.is_negative() {
                format!("-{raw}")
            } else {
                raw.to_owned()
            };
            return Err(Diagnostic::invalid_image_size(dimension, &found, origin));
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        };
        if Self::length_to_emu(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        }
        Ok(Length::new(numerator, denominator, unit))
    }

    fn lower_table_columns(expression: syntax::Expression) -> Result<Vec<Length>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "columns",
                "a list of absolute lengths",
                origin,
            )]);
        };
        let list_origin = list.origin();
        let mut columns = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            match Self::lower_length(item) {
                Ok(length) => columns.push(length),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if columns.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::empty_table_columns(list_origin));
        }
        if diagnostics.is_empty() {
            let total = columns.iter().try_fold(0_u32, |total, length| {
                let (numerator, denominator, unit) = (*length).into_parts();
                let width = Self::length_to_twips(numerator, denominator, unit)?;
                total.checked_add(width)
            });
            if total.is_none() {
                diagnostics.push(Diagnostic::invalid_table_width(
                    "combined column widths overflow the Word table width",
                    list_origin,
                ));
            }
        }
        if diagnostics.is_empty() {
            Ok(columns)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_length(expression: syntax::Expression) -> Result<Length, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_width("<non-scalar>", origin));
        };
        let raw = token.text();
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::LengthLiteral {
            let found = if expression.is_negative() {
                format!("-{raw}")
            } else {
                raw.to_owned()
            };
            return Err(Diagnostic::invalid_table_width(&found, origin));
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        };
        if Self::length_to_twips(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        }
        Ok(Length::new(numerator, denominator, unit))
    }

    fn split_absolute_length(raw: &str) -> Option<(&str, LengthUnit)> {
        if let Some(number) = raw.strip_suffix("pt") {
            Some((number, LengthUnit::Points))
        } else if let Some(number) = raw.strip_suffix("mm") {
            Some((number, LengthUnit::Millimeters))
        } else if let Some(number) = raw.strip_suffix("cm") {
            Some((number, LengthUnit::Centimeters))
        } else {
            raw.strip_suffix("in")
                .map(|number| (number, LengthUnit::Inches))
        }
    }

    fn parse_positive_decimal(raw: &str) -> Option<(u128, u128)> {
        let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
        let denominator = 10_u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        let whole = whole.parse::<u128>().ok()?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>().ok()?
        };
        let numerator = whole.checked_mul(denominator)?.checked_add(fraction)?;
        (numerator > 0).then_some((numerator, denominator))
    }

    fn length_to_twips(numerator: u128, denominator: u128, unit: LengthUnit) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (20_u128, 1_u128),
            LengthUnit::Millimeters => (7_200, 127),
            LengthUnit::Centimeters => (72_000, 127),
            LengthUnit::Inches => (1_440, 1),
        };
        let rounded =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)?;
        let rounded = u32::try_from(rounded).ok()?;
        (rounded > 0).then_some(rounded)
    }

    fn length_to_emu(numerator: u128, denominator: u128, unit: LengthUnit) -> Option<i64> {
        const MAX_POSITIVE_COORDINATE: u128 = 27_273_042_316_900;
        let factor = match unit {
            LengthUnit::Points => 12_700_u128,
            LengthUnit::Millimeters => 36_000,
            LengthUnit::Centimeters => 360_000,
            LengthUnit::Inches => 914_400,
        };
        let rounded = Self::round_scaled(numerator, denominator, factor, 1)?;
        (rounded > 0 && rounded <= MAX_POSITIVE_COORDINATE)
            .then(|| i64::try_from(rounded).ok())
            .flatten()
    }

    fn round_scaled(
        numerator: u128,
        denominator: u128,
        factor_numerator: u128,
        factor_denominator: u128,
    ) -> Option<u128> {
        let scaled_numerator = numerator.checked_mul(factor_numerator)?;
        let scaled_denominator = denominator.checked_mul(factor_denominator)?;
        let whole = scaled_numerator / scaled_denominator;
        let remainder = scaled_numerator % scaled_denominator;
        whole.checked_add((remainder >= scaled_denominator / 2 + scaled_denominator % 2) as u128)
    }

    fn lower_table_rows(
        expression: syntax::Expression,
        column_count: Option<usize>,
    ) -> Result<Vec<TableRow>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "rows",
                "a list of string lists",
                origin,
            )]);
        };
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for row in list.items() {
            match Self::lower_table_row(row, "row", column_count) {
                Ok(row) => rows.push(row),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(rows)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table_row(
        expression: syntax::Expression,
        row_kind: &str,
        column_count: Option<usize>,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                row_kind,
                "a list of strings",
                origin,
            )]);
        };
        let mut cells = Vec::new();
        let mut diagnostics = Vec::new();
        for cell in list.items() {
            match Self::lower_table_cell(cell, row_kind) {
                Ok(cell) => cells.push(cell),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if let Some(expected) = column_count
            && cells.len() != expected
        {
            diagnostics.push(Diagnostic::table_column_mismatch(
                row_kind,
                expected,
                cells.len(),
                list.origin(),
            ));
        }
        if diagnostics.is_empty() {
            Ok(TableRow::new(cells, origin))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table_cell(
        expression: syntax::Expression,
        row_kind: &str,
    ) -> Result<TableCell, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text,
            provenance,
            token_origin,
        )));
        Ok(TableCell::new(content, origin))
    }

    fn decode_string_literal(
        raw: &str,
        origin: SourceSpan,
    ) -> Result<(String, TextProvenance), Diagnostic> {
        let content = &raw[1..raw.len() - 1];
        let mut text = String::new();
        let mut provenance = TextProvenance::new();
        let mut cursor = 0;
        while cursor < content.len() {
            let character = content[cursor..]
                .chars()
                .next()
                .expect("cursor is inside a non-empty string literal");
            if character != '\\' {
                let length = character.len_utf8();
                let output_start = text.len();
                text.push(character);
                provenance.push(
                    output_start,
                    length,
                    origin.byte_subspan(cursor + 1, length),
                );
                cursor += length;
                continue;
            }

            let escape_start = cursor;
            cursor += 1;
            let Some(escaped) = content[cursor..].chars().next() else {
                return Err(Diagnostic::invalid_string_escape(
                    "\\",
                    origin.byte_subspan(escape_start + 1, 1),
                ));
            };
            let decoded = match escaped {
                'n' => {
                    cursor += 1;
                    '\n'
                }
                'r' => {
                    cursor += 1;
                    '\r'
                }
                't' => {
                    cursor += 1;
                    '\t'
                }
                '\\' => {
                    cursor += 1;
                    '\\'
                }
                '"' => {
                    cursor += 1;
                    '"'
                }
                '\'' => {
                    cursor += 1;
                    '\''
                }
                'u' if content[cursor + 1..].starts_with('{') => {
                    let digits_start = cursor + 2;
                    let Some(relative_end) = content[digits_start..].find('}') else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..],
                            origin.byte_subspan(escape_start + 1, content.len() - escape_start),
                        ));
                    };
                    let digits_end = digits_start + relative_end;
                    let digits = &content[digits_start..digits_end];
                    let Some(value) = (!digits.is_empty())
                        .then(|| u32::from_str_radix(digits, 16).ok())
                        .flatten()
                        .and_then(char::from_u32)
                    else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..=digits_end],
                            origin.byte_subspan(escape_start + 1, digits_end + 1 - escape_start),
                        ));
                    };
                    cursor = digits_end + 1;
                    value
                }
                _ => {
                    let escape_length = 1 + escaped.len_utf8();
                    return Err(Diagnostic::invalid_string_escape(
                        &content[escape_start..escape_start + escape_length],
                        origin.byte_subspan(escape_start + 1, escape_length),
                    ));
                }
            };
            let source_length = cursor - escape_start;
            let output_start = text.len();
            text.push(decoded);
            provenance.push(
                output_start,
                decoded.len_utf8(),
                origin.byte_subspan(escape_start + 1, source_length),
            );
        }
        Ok((text, provenance))
    }

    fn lower_prose_paragraph(
        paragraph: syntax::ProseParagraph,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut content = InlineSequence::new();
        let mut line_count = 0_u32;
        let mut escaped_line_count = 0_u32;
        let mut diagnostics = Vec::new();

        for line in paragraph.lines() {
            if line_count > 0 {
                content.push_generated_text(" ");
            }
            if line.is_escaped() {
                escaped_line_count += 1;
            }
            if let Some(line_content) = line.content() {
                match Self::lower_inline_sequence(line_content) {
                    Ok(line_content) => {
                        for inline in line_content.into_items() {
                            content.push(inline);
                        }
                    }
                    Err(mut inline_diagnostics) => diagnostics.append(&mut inline_diagnostics),
                }
            }
            line_count += 1;
        }

        if diagnostics.is_empty() {
            Ok(Paragraph::new(
                content,
                None,
                paragraph.origin(),
                ParagraphSyntaxOrigin::Prose {
                    line_count,
                    escaped_line_count,
                },
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_inline_sequence(
        sequence: syntax::InlineSequence,
    ) -> Result<InlineSequence, Vec<Diagnostic>> {
        let mut content = InlineSequence::new();
        let mut diagnostics = Vec::new();
        for inline in sequence.items() {
            match inline {
                syntax::Inline::Text(text) => {
                    let origin = text.origin();
                    let mut value = String::new();
                    let mut provenance = TextProvenance::new();
                    for token in text.tokens() {
                        let output_start = value.len();
                        value.push_str(token.text());
                        provenance.push(
                            output_start,
                            token.text().len(),
                            SourceSpan::from_range(token.text_range()),
                        );
                    }
                    content.push(Inline::Text(TextFragment::from_source(
                        value, provenance, origin,
                    )));
                }
                syntax::Inline::Strong(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Strong {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Strong {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Emphasis(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Emphasis {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Emphasis {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Underline(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Underline {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Underline {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Superscript(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Superscript {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Superscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Subscript(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Subscript {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Subscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Strikethrough(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Strikethrough {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Strikethrough {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Field(field) => match Self::lower_inline_field(field) {
                    Ok(field) => content.push(Inline::Field(field)),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                },
            }
        }
        if diagnostics.is_empty() {
            Ok(content)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_inline_field(
        field: syntax::FieldInterpolation,
    ) -> Result<InlineFieldIntent, Diagnostic> {
        let origin = field.origin();
        let Some(call) = field.call() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field interpolation has no call",
                origin,
            ));
        };
        let mut identifiers = call.identifiers();
        let Some(namespace) = identifiers.next() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field call has no namespace",
                origin,
            ));
        };
        let Some(method) = identifiers.next() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field call has no method",
                origin,
            ));
        };
        let call_name = format!("{}.{}", namespace.text(), method.text());
        let kind = match call_name.as_str() {
            "word.page_number" => InlineFieldKind::PageNumber,
            "word.page_count" => InlineFieldKind::PageCount,
            _ => return Err(Diagnostic::unsupported_field_call(&call_name, origin)),
        };
        if let Some(argument) = call.arguments().next() {
            let name = argument
                .name()
                .map_or_else(|| "<unnamed>".to_owned(), |token| token.text().to_owned());
            return Err(Diagnostic::unsupported_field_argument(
                &call_name,
                &name,
                argument.origin(),
            ));
        }
        Ok(InlineFieldIntent::new(kind, origin))
    }
}
