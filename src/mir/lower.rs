use crate::hir;
use crate::source::SourceSpan;

use super::{
    Document, Paragraph, ParagraphProperties, Run, RunProperties, Section, Story, WordStyleCatalog,
};

pub(crate) struct HirLower {
    document: hir::Document,
}

impl HirLower {
    pub(crate) const fn new(document: hir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (paragraphs, origin, section_origin, syntax) = self.document.into_parts();
        let mut includes_headings = false;
        let paragraphs = paragraphs
            .into_iter()
            .map(|paragraph| {
                let (content, role, origin, syntax) = paragraph.into_parts();
                let properties = match role {
                    hir::ParagraphRole::Body => ParagraphProperties::default(),
                    hir::ParagraphRole::Heading(level) => {
                        includes_headings = true;
                        ParagraphProperties::heading(level.value())
                    }
                };
                let mut runs = Vec::new();
                Self::lower_inline_sequence(content, RunProperties::default(), None, &mut runs);
                Paragraph::new(runs, properties, origin, syntax)
            })
            .collect();
        Document::new(
            Section::new(Story::new(paragraphs), section_origin),
            WordStyleCatalog::new(includes_headings),
            origin,
            syntax,
        )
    }

    fn lower_inline_sequence(
        sequence: hir::InlineSequence,
        properties: RunProperties,
        style_origin: Option<SourceSpan>,
        runs: &mut Vec<Run>,
    ) {
        for inline in sequence.into_items() {
            match inline {
                hir::Inline::Text(fragment) => {
                    let (text, provenance, text_origin) = fragment.into_parts();
                    if text.is_empty() {
                        continue;
                    }
                    let origin = Self::cover_origins(text_origin, style_origin);
                    let run = Run::new(text, properties, provenance, origin);
                    if let Some(previous) = runs
                        .last_mut()
                        .filter(|previous| previous.properties() == properties)
                    {
                        previous.append(run);
                    } else {
                        runs.push(run);
                    }
                }
                hir::Inline::Strong { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_bold(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Emphasis { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_italic(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
            }
        }
    }

    fn cover_origins(left: Option<SourceSpan>, right: Option<SourceSpan>) -> Option<SourceSpan> {
        match (left, right) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        }
    }
}
