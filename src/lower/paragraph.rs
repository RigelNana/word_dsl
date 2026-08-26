use super::*;

impl MirLower {
    pub(super) fn lower_paragraph_format(format: mir::WordParagraphFormat) -> WordParagraphFormat {
        let (alignment, indentation, spacing, pagination, tabs) = format.into_parts();
        let (keep_with_next, keep_together, widow_control, page_break_before) =
            pagination.into_parts();
        let alignment = alignment.map(|alignment| match alignment {
            mir::WordParagraphAlignment::Left => WordParagraphAlignment::Left,
            mir::WordParagraphAlignment::Center => WordParagraphAlignment::Center,
            mir::WordParagraphAlignment::Right => WordParagraphAlignment::Right,
            mir::WordParagraphAlignment::Justified => WordParagraphAlignment::Justified,
        });
        let (start, end, first_line, hanging) = indentation.into_parts();
        let indentation = WordParagraphIndentation::from_validated(
            start.map(|value| Twips::from_validated(value.value())),
            end.map(|value| Twips::from_validated(value.value())),
            first_line.map(|value| Twips::from_validated(value.value())),
            hanging.map(|value| Twips::from_validated(value.value())),
        );
        let (before, after, line) = spacing.into_parts();
        let line = line.map(|line| match line {
            mir::WordLineSpacing::Multiple(value) => WordLineSpacing::Multiple(value),
            mir::WordLineSpacing::Exact(value) => {
                WordLineSpacing::Exact(Twips::from_validated(value.value()))
            }
            mir::WordLineSpacing::AtLeast(value) => {
                WordLineSpacing::AtLeast(Twips::from_validated(value.value()))
            }
        });
        let spacing = WordParagraphSpacing::from_validated(
            before.map(|value| Twips::from_validated(value.value())),
            after.map(|value| Twips::from_validated(value.value())),
            line,
        );
        let tabs = tabs
            .into_iter()
            .map(|tab| {
                let (position, alignment, leader) = tab.into_parts();
                let alignment = match alignment {
                    mir::WordTabAlignment::Start => WordTabAlignment::Start,
                    mir::WordTabAlignment::Center => WordTabAlignment::Center,
                    mir::WordTabAlignment::End => WordTabAlignment::End,
                    mir::WordTabAlignment::Decimal => WordTabAlignment::Decimal,
                    mir::WordTabAlignment::Bar => WordTabAlignment::Bar,
                    mir::WordTabAlignment::Clear => WordTabAlignment::Clear,
                };
                let leader = match leader {
                    mir::WordTabLeader::None => WordTabLeader::None,
                    mir::WordTabLeader::Dot => WordTabLeader::Dot,
                    mir::WordTabLeader::Hyphen => WordTabLeader::Hyphen,
                    mir::WordTabLeader::Underscore => WordTabLeader::Underscore,
                    mir::WordTabLeader::Heavy => WordTabLeader::Heavy,
                    mir::WordTabLeader::MiddleDot => WordTabLeader::MiddleDot,
                };
                WordTabStop::from_validated(
                    Twips::from_validated(position.value()),
                    alignment,
                    leader,
                )
            })
            .collect();
        WordParagraphFormat::new(
            alignment,
            indentation,
            spacing,
            WordParagraphPagination::from_validated(
                keep_with_next,
                keep_together,
                widow_control,
                page_break_before,
            ),
            tabs,
        )
    }
}
