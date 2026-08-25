use super::*;

impl HirLower {
    pub(super) fn lower_paragraph(
        content: hir::InlineSequence,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Paragraph {
        let mut runs = Vec::new();
        Self::lower_inline_sequence(content, RunProperties::default(), None, &mut runs);
        Paragraph::new(runs, properties, origin, syntax)
    }
    pub(super) fn lower_inline_sequence(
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
                    if let Some(previous) = runs.last_mut().filter(|previous| {
                        previous.is_text() && previous.properties() == properties
                    }) {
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
                hir::Inline::Underline { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_underline(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Superscript { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_superscript(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Subscript { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_subscript(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Strikethrough { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_strikethrough(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Field(field) => {
                    let (kind, field_origin) = field.into_parts();
                    let plan = match kind {
                        hir::InlineFieldKind::PageNumber => {
                            WordFieldPlan::page_number(field_origin)
                        }
                        hir::InlineFieldKind::PageCount => WordFieldPlan::page_count(field_origin),
                    };
                    runs.push(Run::field(
                        plan,
                        properties,
                        Self::cover_origins(Some(field_origin), style_origin),
                    ));
                }
            }
        }
    }
    pub(super) fn cover_origins(
        left: Option<SourceSpan>,
        right: Option<SourceSpan>,
    ) -> Option<SourceSpan> {
        match (left, right) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        }
    }
}
