use super::*;

impl HirLower {
    pub(super) fn lower_paragraph_format(format: hir::ParagraphFormat) -> WordParagraphFormat {
        let (
            alignment,
            direction,
            text_direction,
            outline_level,
            indentation,
            spacing,
            pagination,
            typography,
            borders,
            shading,
            tabs,
        ) = format.into_parts();
        let (keep_with_next, keep_together, widow_control, page_break_before) =
            pagination.into_parts();
        let alignment = alignment.map(|alignment| match alignment {
            hir::ParagraphAlignment::Left => WordParagraphAlignment::Left,
            hir::ParagraphAlignment::Center => WordParagraphAlignment::Center,
            hir::ParagraphAlignment::Right => WordParagraphAlignment::Right,
            hir::ParagraphAlignment::Justified => WordParagraphAlignment::Justified,
            hir::ParagraphAlignment::Distributed => WordParagraphAlignment::Distributed,
        });
        let direction = direction.map(|direction| match direction {
            hir::ParagraphDirection::Ltr => WordParagraphDirection::Ltr,
            hir::ParagraphDirection::Rtl => WordParagraphDirection::Rtl,
        });
        let text_direction = text_direction.map(|value| match value {
            hir::ParagraphTextDirection::Horizontal => WordTextDirection::Horizontal,
            hir::ParagraphTextDirection::Vertical => WordTextDirection::Vertical,
            hir::ParagraphTextDirection::BottomToTop => WordTextDirection::BottomToTop,
            hir::ParagraphTextDirection::HorizontalRotated => WordTextDirection::HorizontalRotated,
            hir::ParagraphTextDirection::VerticalRotated => WordTextDirection::VerticalRotated,
            hir::ParagraphTextDirection::VerticalLeftToRightRotated => {
                WordTextDirection::VerticalLeftToRightRotated
            }
        });
        let outline_level = outline_level.map(|level| match level {
            hir::ParagraphOutlineLevel::Body => WordOutlineLevel::from_validated(9),
            hir::ParagraphOutlineLevel::Level(value) => WordOutlineLevel::from_validated(value - 1),
        });
        let (
            start,
            start_chars,
            end,
            end_chars,
            first_line,
            first_line_chars,
            hanging,
            hanging_chars,
        ) = indentation.into_parts();
        let lower_signed_twips = |value: hir::SignedLength| {
            let (negative, length) = value.into_parts();
            let magnitude = i32::try_from(Self::lower_nonnegative_twips(length).value())
                .expect("validated signed indentation fits in i32");
            if negative { -magnitude } else { magnitude }
        };
        let indentation = WordParagraphIndentation::new(
            start.map(lower_signed_twips),
            start_chars
                .map(|value| i32::try_from(value.value()).expect("validated character indent")),
            end.map(lower_signed_twips),
            end_chars
                .map(|value| i32::try_from(value.value()).expect("validated character indent")),
            first_line.map(Self::lower_nonnegative_twips),
            first_line_chars
                .map(|value| i32::try_from(value.value()).expect("validated character indent")),
            hanging.map(Self::lower_nonnegative_twips),
            hanging_chars
                .map(|value| i32::try_from(value.value()).expect("validated character indent")),
        );
        let spacing = Self::lower_paragraph_spacing(spacing);
        let (
            snap_to_grid,
            line_numbering,
            hyphenation,
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment,
        ) = typography.into_parts();
        let typography = WordParagraphTypography::new((
            snap_to_grid,
            line_numbering.map(|value| match value {
                hir::ParagraphLineNumbering::Include => WordLineNumbering::Include,
                hir::ParagraphLineNumbering::Suppress => WordLineNumbering::Suppress,
            }),
            hyphenation.map(|value| match value {
                hir::HyphenationMode::Auto => WordHyphenation::Auto,
                hir::HyphenationMode::None => WordHyphenation::None,
            }),
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment.map(|value| match value {
                hir::TextAlignment::Auto => WordTextAlignment::Auto,
                hir::TextAlignment::Top => WordTextAlignment::Top,
                hir::TextAlignment::Center => WordTextAlignment::Center,
                hir::TextAlignment::Baseline => WordTextAlignment::Baseline,
                hir::TextAlignment::Bottom => WordTextAlignment::Bottom,
            }),
        ));
        let borders = Self::lower_paragraph_borders(borders);
        let shading = shading.map(Self::lower_paragraph_shading);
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
            alignment,
            direction,
            text_direction,
            outline_level,
            indentation,
            spacing,
            WordParagraphPagination::new(
                keep_with_next,
                keep_together,
                widow_control,
                page_break_before,
            ),
            typography,
            borders,
            shading,
            tabs,
        )
    }

    pub(super) fn lower_paragraph_spacing(spacing: hir::ParagraphSpacing) -> WordParagraphSpacing {
        let (before, before_lines, after, after_lines, line) = spacing.into_parts();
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
        WordParagraphSpacing::new(
            before.map(Self::lower_nonnegative_twips),
            before_lines.map(hir::LineUnitSpacing::value),
            after.map(Self::lower_nonnegative_twips),
            after_lines.map(hir::LineUnitSpacing::value),
            line,
        )
    }

    fn lower_paragraph_borders(borders: hir::ParagraphBorders) -> WordParagraphBorders {
        let (top, left, bottom, right, between, bar) = borders.into_parts();
        WordParagraphBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            between.map(Self::lower_paragraph_border),
            bar.map(Self::lower_paragraph_border),
        )
    }

    pub(super) fn lower_paragraph_border(border: hir::ParagraphBorder) -> WordParagraphBorder {
        let (style, size, space, color) = border.into_parts();
        WordParagraphBorder::from_validated(
            match style {
                hir::BorderStyle::None => WordBorderStyle::None,
                hir::BorderStyle::Single => WordBorderStyle::Single,
                hir::BorderStyle::Thick => WordBorderStyle::Thick,
                hir::BorderStyle::Double => WordBorderStyle::Double,
                hir::BorderStyle::Dotted => WordBorderStyle::Dotted,
                hir::BorderStyle::Dashed => WordBorderStyle::Dashed,
                hir::BorderStyle::DotDash => WordBorderStyle::DotDash,
                hir::BorderStyle::DotDotDash => WordBorderStyle::DotDotDash,
                hir::BorderStyle::Triple => WordBorderStyle::Triple,
                hir::BorderStyle::ThinThickSmallGap => WordBorderStyle::ThinThickSmallGap,
                hir::BorderStyle::ThickThinSmallGap => WordBorderStyle::ThickThinSmallGap,
                hir::BorderStyle::ThinThickThinSmallGap => WordBorderStyle::ThinThickThinSmallGap,
                hir::BorderStyle::ThinThickMediumGap => WordBorderStyle::ThinThickMediumGap,
                hir::BorderStyle::ThickThinMediumGap => WordBorderStyle::ThickThinMediumGap,
                hir::BorderStyle::ThinThickThinMediumGap => WordBorderStyle::ThinThickThinMediumGap,
                hir::BorderStyle::ThinThickLargeGap => WordBorderStyle::ThinThickLargeGap,
                hir::BorderStyle::ThickThinLargeGap => WordBorderStyle::ThickThinLargeGap,
                hir::BorderStyle::ThinThickThinLargeGap => WordBorderStyle::ThinThickThinLargeGap,
                hir::BorderStyle::Wave => WordBorderStyle::Wave,
                hir::BorderStyle::DoubleWave => WordBorderStyle::DoubleWave,
                hir::BorderStyle::DashSmallGap => WordBorderStyle::DashSmallGap,
                hir::BorderStyle::DashDotStroked => WordBorderStyle::DashDotStroked,
                hir::BorderStyle::ThreeDEmboss => WordBorderStyle::ThreeDEmboss,
                hir::BorderStyle::ThreeDEngrave => WordBorderStyle::ThreeDEngrave,
                hir::BorderStyle::Outset => WordBorderStyle::Outset,
                hir::BorderStyle::Inset => WordBorderStyle::Inset,
            },
            size.map(|value| WordBorderSize::from_validated(value.value())),
            space.map(|value| WordBorderSpace::from_validated(value.value())),
            color.map(Self::lower_paragraph_color),
        )
    }

    fn lower_paragraph_color(color: hir::ParagraphColor) -> WordParagraphColor {
        match color {
            hir::ParagraphColor::Rgb(value) => {
                WordParagraphColor::Rgb(WordColor::from_validated(value.value()))
            }
            hir::ParagraphColor::Auto => WordParagraphColor::Auto,
        }
    }

    pub(super) fn lower_paragraph_shading(shading: hir::ParagraphShading) -> WordParagraphShading {
        let (fill, color, pattern) = shading.into_parts();
        WordParagraphShading::new(
            fill.map(Self::lower_paragraph_color),
            color.map(Self::lower_paragraph_color),
            match pattern {
                hir::ShadingPattern::Clear => WordShadingPattern::Clear,
                hir::ShadingPattern::Solid => WordShadingPattern::Solid,
                hir::ShadingPattern::Percent5 => WordShadingPattern::Percent5,
                hir::ShadingPattern::Percent10 => WordShadingPattern::Percent10,
                hir::ShadingPattern::Percent20 => WordShadingPattern::Percent20,
                hir::ShadingPattern::Percent25 => WordShadingPattern::Percent25,
                hir::ShadingPattern::Percent50 => WordShadingPattern::Percent50,
                hir::ShadingPattern::Percent75 => WordShadingPattern::Percent75,
            },
        )
    }
}
