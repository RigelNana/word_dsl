use super::*;

impl HirLower {
    pub(super) fn lower_paragraph_format(format: hir::ParagraphFormat) -> WordParagraphFormat {
        let (alignment, indentation, spacing, pagination, tabs) = format.into_parts();
        let (keep_with_next, keep_together, widow_control, page_break_before) =
            pagination.into_parts();
        let (start, end, first_line, hanging) = indentation.into_parts();
        let indentation = WordParagraphIndentation::new(
            start.map(Self::lower_twips),
            end.map(Self::lower_twips),
            first_line.map(Self::lower_twips),
            hanging.map(Self::lower_twips),
        );
        let (before, after, line) = spacing.into_parts();
        let line = line.map(|line| match line {
            hir::LineSpacing::Multiple {
                numerator,
                denominator,
            } => WordLineSpacing::Multiple(
                Self::round_scaled(numerator, denominator, 240, 1)
                    .and_then(|value| u32::try_from(value).ok())
                    .expect("Surface validation guarantees representable line spacing"),
            ),
            hir::LineSpacing::Exact(length) => WordLineSpacing::Exact(Self::lower_twips(length)),
            hir::LineSpacing::AtLeast(length) => {
                WordLineSpacing::AtLeast(Self::lower_twips(length))
            }
        });
        let spacing = WordParagraphSpacing::new(
            before.map(Self::lower_twips),
            after.map(Self::lower_twips),
            line,
        );
        let tabs = tabs
            .into_iter()
            .map(|tab| {
                let (position, alignment, leader) = tab.into_parts();
                let alignment = match alignment {
                    hir::TabAlignment::Start => WordTabAlignment::Start,
                    hir::TabAlignment::Center => WordTabAlignment::Center,
                    hir::TabAlignment::End => WordTabAlignment::End,
                    hir::TabAlignment::Decimal => WordTabAlignment::Decimal,
                    hir::TabAlignment::Bar => WordTabAlignment::Bar,
                    hir::TabAlignment::Clear => WordTabAlignment::Clear,
                };
                let leader = match leader {
                    hir::TabLeader::None => WordTabLeader::None,
                    hir::TabLeader::Dot => WordTabLeader::Dot,
                    hir::TabLeader::Hyphen => WordTabLeader::Hyphen,
                    hir::TabLeader::Underscore => WordTabLeader::Underscore,
                    hir::TabLeader::Heavy => WordTabLeader::Heavy,
                    hir::TabLeader::MiddleDot => WordTabLeader::MiddleDot,
                };
                WordTabStop::new(Self::lower_twips(position), alignment, leader)
            })
            .collect();
        WordParagraphFormat::new(
            alignment.map(|alignment| match alignment {
                hir::ParagraphAlignment::Left => WordParagraphAlignment::Left,
                hir::ParagraphAlignment::Center => WordParagraphAlignment::Center,
                hir::ParagraphAlignment::Right => WordParagraphAlignment::Right,
                hir::ParagraphAlignment::Justified => WordParagraphAlignment::Justified,
            }),
            indentation,
            spacing,
            WordParagraphPagination::new(
                keep_with_next,
                keep_together,
                widow_control,
                page_break_before,
            ),
            tabs,
        )
    }
}
