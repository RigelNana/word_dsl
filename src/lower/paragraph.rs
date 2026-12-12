use super::*;

impl MirLower {
    pub(super) fn lower_paragraph_format(
        format: mir::WordParagraphFormat,
        effective_font_half_points: Option<u16>,
    ) -> WordParagraphFormat {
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
            mir::WordParagraphAlignment::Left => WordParagraphAlignment::Left,
            mir::WordParagraphAlignment::Center => WordParagraphAlignment::Center,
            mir::WordParagraphAlignment::Right => WordParagraphAlignment::Right,
            mir::WordParagraphAlignment::Justified => WordParagraphAlignment::Justified,
            mir::WordParagraphAlignment::Distributed => WordParagraphAlignment::Distributed,
        });
        let direction = direction.map(|direction| match direction {
            mir::WordParagraphDirection::Ltr => WordParagraphDirection::Ltr,
            mir::WordParagraphDirection::Rtl => WordParagraphDirection::Rtl,
        });
        let text_direction = text_direction.map(|value| match value {
            mir::WordTextDirection::Horizontal => WordTextDirection::Horizontal,
            mir::WordTextDirection::Vertical => WordTextDirection::Vertical,
            mir::WordTextDirection::BottomToTop => WordTextDirection::BottomToTop,
            mir::WordTextDirection::HorizontalRotated => WordTextDirection::HorizontalRotated,
            mir::WordTextDirection::VerticalRotated => WordTextDirection::VerticalRotated,
            mir::WordTextDirection::VerticalLeftToRightRotated => {
                WordTextDirection::VerticalLeftToRightRotated
            }
        });
        let outline_level =
            outline_level.map(|level| WordOutlineLevel::from_validated(level.value()));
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
        let start = start.or_else(|| {
            start_chars
                .zip(effective_font_half_points)
                .and_then(|(chars, half_points)| {
                    Self::character_indent_fallback_twips(chars, half_points)
                })
        });
        let end = end.or_else(|| {
            end_chars
                .zip(effective_font_half_points)
                .and_then(|(chars, half_points)| {
                    Self::character_indent_fallback_twips(chars, half_points)
                })
        });
        let first_line = first_line
            .map(|value| Twips::from_validated(value.value()))
            .or_else(|| {
                first_line_chars
                    .zip(effective_font_half_points)
                    .and_then(|(chars, half_points)| {
                        Self::character_indent_fallback_unsigned_twips(chars, half_points)
                    })
            });
        let hanging = hanging
            .map(|value| Twips::from_validated(value.value()))
            .or_else(|| {
                hanging_chars
                    .zip(effective_font_half_points)
                    .and_then(|(chars, half_points)| {
                        Self::character_indent_fallback_unsigned_twips(chars, half_points)
                    })
            });
        let indentation = WordParagraphIndentation::from_validated(
            start,
            start_chars,
            end,
            end_chars,
            first_line,
            first_line_chars,
            hanging,
            hanging_chars,
        );
        let (before, before_lines, after, after_lines, line) = spacing.into_parts();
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
            before_lines,
            after.map(|value| Twips::from_validated(value.value())),
            after_lines,
            line,
        );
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
                mir::WordLineNumbering::Include => WordLineNumbering::Include,
                mir::WordLineNumbering::Suppress => WordLineNumbering::Suppress,
            }),
            hyphenation.map(|value| match value {
                mir::WordHyphenation::Auto => WordHyphenation::Auto,
                mir::WordHyphenation::None => WordHyphenation::None,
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
                mir::WordTextAlignment::Auto => WordTextAlignment::Auto,
                mir::WordTextAlignment::Top => WordTextAlignment::Top,
                mir::WordTextAlignment::Center => WordTextAlignment::Center,
                mir::WordTextAlignment::Baseline => WordTextAlignment::Baseline,
                mir::WordTextAlignment::Bottom => WordTextAlignment::Bottom,
            }),
        ));
        let borders = Self::lower_paragraph_borders(borders);
        let shading = shading.map(Self::lower_paragraph_shading);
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
            direction,
            text_direction,
            outline_level,
            indentation,
            spacing,
            WordParagraphPagination::from_validated(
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

    fn lower_paragraph_borders(borders: mir::WordParagraphBorders) -> WordParagraphBorders {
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

    pub(super) fn lower_paragraph_border(border: mir::WordParagraphBorder) -> WordParagraphBorder {
        let (style, size, space, color) = border.into_parts();
        WordParagraphBorder::from_validated(
            match style {
                mir::WordBorderStyle::None => WordBorderStyle::None,
                mir::WordBorderStyle::Single => WordBorderStyle::Single,
                mir::WordBorderStyle::Thick => WordBorderStyle::Thick,
                mir::WordBorderStyle::Double => WordBorderStyle::Double,
                mir::WordBorderStyle::Dotted => WordBorderStyle::Dotted,
                mir::WordBorderStyle::Dashed => WordBorderStyle::Dashed,
                mir::WordBorderStyle::DotDash => WordBorderStyle::DotDash,
                mir::WordBorderStyle::DotDotDash => WordBorderStyle::DotDotDash,
                mir::WordBorderStyle::Triple => WordBorderStyle::Triple,
                mir::WordBorderStyle::ThinThickSmallGap => WordBorderStyle::ThinThickSmallGap,
                mir::WordBorderStyle::ThickThinSmallGap => WordBorderStyle::ThickThinSmallGap,
                mir::WordBorderStyle::ThinThickThinSmallGap => {
                    WordBorderStyle::ThinThickThinSmallGap
                }
                mir::WordBorderStyle::ThinThickMediumGap => WordBorderStyle::ThinThickMediumGap,
                mir::WordBorderStyle::ThickThinMediumGap => WordBorderStyle::ThickThinMediumGap,
                mir::WordBorderStyle::ThinThickThinMediumGap => {
                    WordBorderStyle::ThinThickThinMediumGap
                }
                mir::WordBorderStyle::ThinThickLargeGap => WordBorderStyle::ThinThickLargeGap,
                mir::WordBorderStyle::ThickThinLargeGap => WordBorderStyle::ThickThinLargeGap,
                mir::WordBorderStyle::ThinThickThinLargeGap => {
                    WordBorderStyle::ThinThickThinLargeGap
                }
                mir::WordBorderStyle::Wave => WordBorderStyle::Wave,
                mir::WordBorderStyle::DoubleWave => WordBorderStyle::DoubleWave,
                mir::WordBorderStyle::DashSmallGap => WordBorderStyle::DashSmallGap,
                mir::WordBorderStyle::DashDotStroked => WordBorderStyle::DashDotStroked,
                mir::WordBorderStyle::ThreeDEmboss => WordBorderStyle::ThreeDEmboss,
                mir::WordBorderStyle::ThreeDEngrave => WordBorderStyle::ThreeDEngrave,
                mir::WordBorderStyle::Outset => WordBorderStyle::Outset,
                mir::WordBorderStyle::Inset => WordBorderStyle::Inset,
            },
            size.map(|value| WordBorderSize::from_validated(value.value())),
            space.map(|value| WordBorderSpace::from_validated(value.value())),
            color.map(Self::lower_paragraph_color),
        )
    }

    fn lower_paragraph_color(color: mir::WordParagraphColor) -> WordParagraphColor {
        match color {
            mir::WordParagraphColor::Rgb(value) => {
                WordParagraphColor::Rgb(RgbColor::from_validated(value.value()))
            }
            mir::WordParagraphColor::Auto => WordParagraphColor::Auto,
        }
    }

    pub(super) fn lower_paragraph_shading(
        shading: mir::WordParagraphShading,
    ) -> WordParagraphShading {
        let (fill, color, pattern) = shading.into_parts();
        WordParagraphShading::new(
            fill.map(Self::lower_paragraph_color),
            color.map(Self::lower_paragraph_color),
            match pattern {
                mir::WordShadingPattern::Clear => WordShadingPattern::Clear,
                mir::WordShadingPattern::Solid => WordShadingPattern::Solid,
                mir::WordShadingPattern::Percent5 => WordShadingPattern::Percent5,
                mir::WordShadingPattern::Percent10 => WordShadingPattern::Percent10,
                mir::WordShadingPattern::Percent20 => WordShadingPattern::Percent20,
                mir::WordShadingPattern::Percent25 => WordShadingPattern::Percent25,
                mir::WordShadingPattern::Percent50 => WordShadingPattern::Percent50,
                mir::WordShadingPattern::Percent75 => WordShadingPattern::Percent75,
            },
        )
    }

    fn character_indent_fallback_twips(
        chars_hundredths: i32,
        font_half_points: u16,
    ) -> Option<i32> {
        let scaled = i64::from(chars_hundredths).checked_mul(i64::from(font_half_points))?;
        let rounded = if scaled >= 0 {
            scaled.checked_add(5)? / 10
        } else {
            scaled.checked_sub(5)? / 10
        };
        i32::try_from(rounded).ok()
    }

    fn character_indent_fallback_unsigned_twips(
        chars_hundredths: i32,
        font_half_points: u16,
    ) -> Option<Twips> {
        let twips = Self::character_indent_fallback_twips(chars_hundredths, font_half_points)?;
        u32::try_from(twips).ok().map(Twips::from_validated)
    }
}
