use crate::diagnostic::Diagnostic;
use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
    TextProvenance,
};
use crate::syntax;
use indexmap::IndexMap;

mod content;
mod font;
mod image;
mod inline;
mod metadata;
mod paragraph;
mod style;
mod table;
mod theme;
mod value;

use super::{
    BaselinePosition, Block, ColorIntent, ColumnCount, Document, EmphasisMark, FontFamilyIntent,
    FontProperties, FontSize, Heading, Image, Inline, InlineFieldIntent, InlineFieldKind,
    InlineSequence, LanguageTag, Length, LengthUnit, LineSpacing, ListBlock, ListItem, ListKind,
    ListStart, Metadata, OutlineLevel, PageSetup, PageSizePreset, Paragraph, ParagraphAlignment,
    ParagraphFormat, ParagraphIndentation, ParagraphPagination, ParagraphSpacing, ParagraphStyle,
    ParagraphStyleBase, ParagraphStyleId, ParagraphStyleProperties, RgbColor, Section,
    StyleCatalog, TabAlignment, TabLeader, TabStop, Table, TableCell, TableLayout,
    TableOfContentsIntent, TableRow, TableWidth, TextFragment, Theme, TocLevelRange,
    UnderlineStyle,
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
}
