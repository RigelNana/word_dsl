use super::*;

/// Largest EMU value accepted by `wp:extent` and `wps:bodyPr` insets
/// (both are 32-bit signed quantities in the OOXML schemas).
const MAX_TEXTBOX_EMU: u128 = i32::MAX as u128;

impl SurfaceDesugar<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_textbox(
        textbox: syntax::Textbox,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Textbox, Vec<Diagnostic>> {
        let origin = textbox.origin();
        const CONSTRUCTOR: &str = "textbox";

        let mut width = None;
        let mut height = None;
        let mut x = None;
        let mut y = None;
        let mut horizontal_relative_to = None;
        let mut vertical_relative_to = None;
        let mut wrap = None;
        let mut margins = None;
        let mut wrap_margins = None;
        let mut text_direction = None;
        let mut vertical_alignment = None;
        let mut fill = None;
        let mut border = None;
        let mut z_index = None;
        let mut allow_overlap = None;
        let mut lock_anchor = None;
        let mut lock_position = None;
        let mut lock_size = None;
        let mut visible = None;
        let mut box_name = None;

        for argument in textbox.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "width" => &mut width,
                "height" => &mut height,
                "x" => &mut x,
                "y" => &mut y,
                "horizontal_relative_to" => &mut horizontal_relative_to,
                "vertical_relative_to" => &mut vertical_relative_to,
                "wrap" => &mut wrap,
                "margin" | "margins" => &mut margins,
                "wrap_margins" => &mut wrap_margins,
                "text_direction" => &mut text_direction,
                "vertical_alignment" => &mut vertical_alignment,
                "fill" => &mut fill,
                "border" => &mut border,
                "z_index" => &mut z_index,
                "allow_overlap" => &mut allow_overlap,
                "lock_anchor" => &mut lock_anchor,
                "lock_position" => &mut lock_position,
                "lock_size" => &mut lock_size,
                "visible" => &mut visible,
                "name" => &mut box_name,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_textbox_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_textbox_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let width = match width {
            Some(value) => {
                Self::lower_textbox_positive_length(CONSTRUCTOR, "width", value, diagnostics)
            }
            None => {
                diagnostics.push(Diagnostic::missing_textbox_argument("width", origin));
                None
            }
        };
        let height = match height {
            Some(value) => {
                Self::lower_textbox_positive_length(CONSTRUCTOR, "height", value, diagnostics)
            }
            None => {
                diagnostics.push(Diagnostic::missing_textbox_argument("height", origin));
                None
            }
        };
        let x = match x {
            Some(value) => Self::lower_textbox_offset(CONSTRUCTOR, "x", value, diagnostics),
            None => Some(Self::zero_offset()),
        };
        let y = match y {
            Some(value) => Self::lower_textbox_offset(CONSTRUCTOR, "y", value, diagnostics),
            None => Some(Self::zero_offset()),
        };
        let horizontal_relative_to = match horizontal_relative_to {
            Some(value) => Self::lower_textbox_horizontal_relative(CONSTRUCTOR, value, diagnostics),
            None => Some(TextboxHorizontalRelativeTo::Column),
        };
        let vertical_relative_to = match vertical_relative_to {
            Some(value) => Self::lower_textbox_vertical_relative(CONSTRUCTOR, value, diagnostics),
            None => Some(TextboxVerticalRelativeTo::Paragraph),
        };
        let wrap = match wrap {
            Some(value) => Self::lower_textbox_wrap(CONSTRUCTOR, value, diagnostics),
            None => Some(TextboxWrap::Square),
        };
        let margins = match margins {
            Some(value) => Self::lower_textbox_margins(CONSTRUCTOR, value, diagnostics),
            None => None,
        };
        let wrap_margins = match wrap_margins {
            Some(value) => Self::lower_textbox_wrap_margins(CONSTRUCTOR, value, diagnostics),
            None => Some(Self::zero_margins()),
        };
        let text_direction = match text_direction {
            Some(value) => Self::lower_textbox_text_direction(CONSTRUCTOR, value, diagnostics),
            None => None,
        };
        let vertical_alignment = match vertical_alignment {
            Some(value) => Self::lower_textbox_vertical_alignment(CONSTRUCTOR, value, diagnostics),
            None => None,
        };
        let fill = match fill {
            Some(value) => Self::lower_textbox_fill(CONSTRUCTOR, value, diagnostics),
            None => Some(TextboxFill::None),
        };
        let border = match border {
            Some(value) => Self::lower_textbox_border(CONSTRUCTOR, value, diagnostics),
            None => Some(TextboxBorder::None),
        };
        let z_index = match z_index {
            Some(value) => Self::lower_textbox_z_index(CONSTRUCTOR, value, diagnostics),
            None => Some(0),
        };
        let allow_overlap = match allow_overlap {
            Some(value) => {
                Self::lower_textbox_boolean(CONSTRUCTOR, "allow_overlap", value, diagnostics)
            }
            None => Some(true),
        };
        let lock_anchor = match lock_anchor {
            Some(value) => {
                Self::lower_textbox_boolean(CONSTRUCTOR, "lock_anchor", value, diagnostics)
            }
            None => Some(false),
        };
        let lock_position = match lock_position {
            Some(value) => {
                Self::lower_textbox_boolean(CONSTRUCTOR, "lock_position", value, diagnostics)
            }
            None => Some(false),
        };
        let lock_size = match lock_size {
            Some(value) => {
                Self::lower_textbox_boolean(CONSTRUCTOR, "lock_size", value, diagnostics)
            }
            None => Some(false),
        };
        let visible = match visible {
            Some(value) => Self::lower_textbox_boolean(CONSTRUCTOR, "visible", value, diagnostics),
            None => Some(true),
        };
        let name = match box_name {
            Some(value) => Self::lower_textbox_string(CONSTRUCTOR, "name", value, diagnostics),
            None => None,
        };

        let previous_nesting = content_controls.replace_list_nesting(None);
        let previous_prose = content_controls.replace_prose_style(None);
        let blocks = Self::lower_blocks(
            textbox.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::TextBox,
            diagnostics,
        );
        content_controls.replace_prose_style(previous_prose);
        content_controls.replace_list_nesting(previous_nesting);
        if blocks.is_empty() {
            diagnostics.push(Diagnostic::empty_textbox_body(origin));
        }

        if diagnostics.is_empty() {
            Ok(Textbox::new(
                width.expect("validated textbox has width"),
                height.expect("validated textbox has height"),
                x.expect("validated textbox has x"),
                y.expect("validated textbox has y"),
                horizontal_relative_to.expect("validated textbox has horizontal_relative_to"),
                vertical_relative_to.expect("validated textbox has vertical_relative_to"),
                wrap.expect("validated textbox has wrap"),
                margins,
                wrap_margins.expect("validated textbox has wrap_margins"),
                text_direction,
                vertical_alignment,
                fill.expect("validated textbox has fill"),
                border.expect("validated textbox has border"),
                z_index.expect("validated textbox has z_index"),
                allow_overlap.expect("validated textbox has allow_overlap"),
                lock_anchor.expect("validated textbox has lock_anchor"),
                lock_position.expect("validated textbox has lock_position"),
                lock_size.expect("validated textbox has lock_size"),
                visible.expect("validated textbox has visible"),
                name,
                blocks,
                origin,
            ))
        } else {
            Err(std::mem::take(diagnostics))
        }
    }

    fn zero_offset() -> SignedLength {
        SignedLength::new(false, Length::new(0, 1, LengthUnit::Points))
    }

    fn zero_margins() -> TextboxMargins {
        TextboxMargins::new(
            Length::new(0, 1, LengthUnit::Points),
            Length::new(0, 1, LengthUnit::Points),
            Length::new(0, 1, LengthUnit::Points),
            Length::new(0, 1, LengthUnit::Points),
        )
    }

    fn lower_textbox_positive_length(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let expected = "a positive absolute `pt`, `mm`, `cm`, or `in` length";
        let origin = expression.origin();
        let length = Self::lower_textbox_length(
            constructor,
            name,
            expected,
            false,
            expression,
            diagnostics,
        )?;
        let (numerator, _, _) = length.into_parts();
        if numerator == 0 {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        }
        Some(length)
    }

    fn lower_textbox_offset(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<SignedLength> {
        let expected = "a signed absolute `pt`, `mm`, `cm`, or `in` length";
        let negative = expression.is_negative();
        let length =
            Self::lower_textbox_length(constructor, name, expected, true, expression, diagnostics)?;
        let (numerator, _, _) = length.into_parts();
        if numerator == 0 {
            return Some(Self::zero_offset());
        }
        Some(SignedLength::new(negative, length))
    }

    fn lower_textbox_margins(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxMargins> {
        let expected =
            "a nonnegative absolute length or a `{ top:, right:, bottom:, left: }` record";
        let origin = expression.origin();
        let is_record = expression.record().is_some();
        let is_scalar_length = !is_record && Self::is_length_scalar(&expression);
        if !is_record && !is_scalar_length {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "margin",
                expected,
                origin,
            ));
            return None;
        }
        if let Some(record) = expression.record() {
            let (top, right, bottom, left) =
                Self::lower_textbox_margin_sides(constructor, "margin", record, true, diagnostics);
            match (top, right, bottom, left) {
                (Some(top), Some(right), Some(bottom), Some(left)) => {
                    Some(TextboxMargins::new(top, right, bottom, left))
                }
                _ => None,
            }
        } else {
            Self::lower_textbox_length(
                constructor,
                "margin",
                "a nonnegative absolute `pt`, `mm`, `cm`, or `in` length",
                false,
                expression,
                diagnostics,
            )
            .map(|length| TextboxMargins::new(length, length, length, length))
        }
    }

    /// `wrap_margins: { top: ..., right: ..., bottom: ..., left: ... }` — any subset of the
    /// four sides is accepted and the missing sides default to zero.
    fn lower_textbox_wrap_margins(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxMargins> {
        let expected = "a `{ top:, right:, bottom:, left: }` record of nonnegative lengths";
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "wrap_margins",
                expected,
                expression.origin(),
            ));
            return None;
        };
        let (top, right, bottom, left) = Self::lower_textbox_margin_sides(
            constructor,
            "wrap_margins",
            record,
            false,
            diagnostics,
        );
        match (top, right, bottom, left) {
            (Some(top), Some(right), Some(bottom), Some(left)) => {
                Some(TextboxMargins::new(top, right, bottom, left))
            }
            _ => None,
        }
    }

    /// Walks one margin record once: unknown keys, duplicates, missing sides (when required),
    /// negative values, and EMU overflow are all diagnosed here.
    #[allow(clippy::type_complexity)]
    fn lower_textbox_margin_sides(
        constructor: &str,
        record_name: &str,
        record: syntax::RecordExpression,
        required: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (
        Option<Length>,
        Option<Length>,
        Option<Length>,
        Option<Length>,
    ) {
        let mut values: [Option<syntax::Expression>; 4] = [None, None, None, None];
        let mut seen = [false; 4];
        for argument in record.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox margin entry has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let index = match name {
                "top" => 0,
                "right" => 1,
                "bottom" => 2,
                "left" => 3,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_textbox_argument(
                        &format!("{record_name}.{unsupported}"),
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if seen[index] {
                diagnostics.push(Diagnostic::duplicate_textbox_argument(
                    &format!("{record_name}.{name}"),
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            seen[index] = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox margin entry has no value",
                    argument_origin,
                ));
                continue;
            };
            values[index] = Some(value);
        }
        let mut lower = |side: &str, index: usize| -> Option<Length> {
            match values[index].take() {
                Some(value) => Self::lower_textbox_length(
                    constructor,
                    &format!("{record_name}.{side}"),
                    "a nonnegative absolute `pt`, `mm`, `cm`, or `in` length",
                    false,
                    value,
                    diagnostics,
                ),
                None if required => {
                    diagnostics.push(Diagnostic::missing_textbox_argument(
                        &format!("{record_name}.{side}"),
                        record.origin(),
                    ));
                    None
                }
                None => Some(Self::zero_length()),
            }
        };
        (
            lower("top", 0),
            lower("right", 1),
            lower("bottom", 2),
            lower("left", 3),
        )
    }

    fn zero_length() -> Length {
        Length::new(0, 1, LengthUnit::Points)
    }

    fn lower_textbox_length(
        constructor: &str,
        name: &str,
        expected: &str,
        allow_negative: bool,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let origin = expression.origin();
        if expression.is_negative() && !allow_negative {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        };
        let raw = token.text();
        if token.kind() != syntax::SyntaxKind::LengthLiteral {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        };
        let Some((numerator, denominator)) = Self::parse_textbox_decimal(number) else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        };
        if numerator > 0 {
            let Some(emu) = Self::length_to_emu(numerator, denominator, unit) else {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    name,
                    expected,
                    origin,
                ));
                return None;
            };
            if emu as u128 > MAX_TEXTBOX_EMU {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    name,
                    "an absolute length of at most 2147483647 EMU",
                    origin,
                ));
                return None;
            }
        }
        Some(Length::new(numerator, denominator, unit))
    }

    fn parse_textbox_decimal(raw: &str) -> Option<(u128, u128)> {
        let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
        let denominator = 10_u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        let whole = whole.parse::<u128>().ok()?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>().ok()?
        };
        Some((
            whole.checked_mul(denominator)?.checked_add(fraction)?,
            denominator,
        ))
    }

    fn is_length_scalar(expression: &syntax::Expression) -> bool {
        !expression.is_negative()
            && expression
                .scalar_token()
                .is_some_and(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
    }

    fn lower_textbox_horizontal_relative(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxHorizontalRelativeTo> {
        const EXPECTED: &str = "one of `.page`, `.margin`, `.column`, or `.character`";
        let origin = expression.origin();
        let value = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "page" => Some(TextboxHorizontalRelativeTo::Page),
                "margin" => Some(TextboxHorizontalRelativeTo::Margin),
                "column" => Some(TextboxHorizontalRelativeTo::Column),
                "character" => Some(TextboxHorizontalRelativeTo::Character),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "horizontal_relative_to",
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_vertical_relative(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxVerticalRelativeTo> {
        const EXPECTED: &str = "one of `.page`, `.margin`, `.paragraph`, or `.line`";
        let origin = expression.origin();
        let value = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "page" => Some(TextboxVerticalRelativeTo::Page),
                "margin" => Some(TextboxVerticalRelativeTo::Margin),
                "paragraph" => Some(TextboxVerticalRelativeTo::Paragraph),
                "line" => Some(TextboxVerticalRelativeTo::Line),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "vertical_relative_to",
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_wrap(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxWrap> {
        const EXPECTED: &str = concat!(
            "one of `.none`, `.square`, `.tight`, `.through`, `.top_and_bottom`, ",
            "`.behind_text`, or `.in_front_of_text`"
        );
        let origin = expression.origin();
        let value = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "none" => Some(TextboxWrap::None),
                "square" => Some(TextboxWrap::Square),
                "tight" => Some(TextboxWrap::Tight),
                "through" => Some(TextboxWrap::Through),
                "top_and_bottom" => Some(TextboxWrap::TopAndBottom),
                "behind_text" => Some(TextboxWrap::BehindText),
                "in_front_of_text" => Some(TextboxWrap::InFrontOfText),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "wrap",
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_z_index(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<u32> {
        const EXPECTED: &str = "an integer from 0 through 4294967295";
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "z_index",
                EXPECTED,
                origin,
            ));
            return None;
        };
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::IntegerLiteral {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "z_index",
                EXPECTED,
                origin,
            ));
            return None;
        }
        match token.text().parse::<u32>() {
            Ok(value) => Some(value),
            Err(_) => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    "z_index",
                    EXPECTED,
                    origin,
                ));
                None
            }
        }
    }

    fn lower_textbox_boolean(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        const EXPECTED: &str = "`true` or `false`";
        let origin = expression.origin();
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
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_string(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        const EXPECTED: &str = "a non-empty string";
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                EXPECTED,
                origin,
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                EXPECTED,
                origin,
            ));
            return None;
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                EXPECTED,
                origin,
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, _)) if text.is_empty() => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    name,
                    EXPECTED,
                    origin,
                ));
                None
            }
            Ok((text, _)) => Some(text),
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn lower_textbox_text_direction(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxTextDirection> {
        const EXPECTED: &str =
            "`.horizontal`, `.vertical_rotated`, `.vertical`, or `.bottom_to_top`";
        let origin = expression.origin();
        let value = (!expression.is_negative())
            .then(|| expression.dot_variant())
            .flatten()
            .and_then(|token| match token.text() {
                "horizontal" => Some(TextboxTextDirection::Horizontal),
                "vertical_rotated" => Some(TextboxTextDirection::VerticalRotated),
                "vertical" => Some(TextboxTextDirection::Vertical),
                "bottom_to_top" => Some(TextboxTextDirection::BottomToTop),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "text_direction",
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_vertical_alignment(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxVerticalAlignment> {
        const EXPECTED: &str = "`.top`, `.center`, or `.bottom`";
        let origin = expression.origin();
        let value = (!expression.is_negative())
            .then(|| expression.dot_variant())
            .flatten()
            .and_then(|token| match token.text() {
                "top" => Some(TextboxVerticalAlignment::Top),
                "center" => Some(TextboxVerticalAlignment::Center),
                "bottom" => Some(TextboxVerticalAlignment::Bottom),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "vertical_alignment",
                EXPECTED,
                origin,
            ));
        }
        value
    }

    fn lower_textbox_rgb_color(expression: &syntax::Expression) -> Option<RgbColor> {
        (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
            .and_then(|token| {
                let raw = token.text();
                (raw.len() == 7)
                    .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                    .flatten()
            })
            .and_then(RgbColor::new)
    }

    fn lower_textbox_fill(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxFill> {
        const EXPECTED: &str = "`.none` or a `#RRGGBB` color";
        let origin = expression.origin();
        let fill = if let Some(token) = (!expression.is_negative())
            .then(|| expression.dot_variant())
            .flatten()
        {
            (token.text() == "none").then_some(TextboxFill::None)
        } else {
            Self::lower_textbox_rgb_color(&expression).map(TextboxFill::Solid)
        };
        if fill.is_none() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "fill",
                EXPECTED,
                origin,
            ));
        }
        fill
    }

    fn lower_textbox_border(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxBorder> {
        const EXPECTED: &str = "`.none` or `{ color: #RRGGBB, width: <length> }`";
        const MAX_LINE_WIDTH_EMU: i64 = 20_116_800;
        let origin = expression.origin();
        if let Some(token) = (!expression.is_negative())
            .then(|| expression.dot_variant())
            .flatten()
        {
            if token.text() == "none" {
                return Some(TextboxBorder::None);
            }
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "border",
                EXPECTED,
                origin,
            ));
            return None;
        }
        let Some(record) = (!expression.is_negative())
            .then(|| expression.record())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "border",
                EXPECTED,
                origin,
            ));
            return None;
        };
        let mut color = None;
        let mut width = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut failed = false;
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox border field has no name",
                    field_origin,
                ));
                failed = true;
                continue;
            };
            let name = name_token.text();
            let qualified = format!("border.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_textbox_argument(
                    &qualified,
                    field_origin,
                ));
                failed = true;
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed textbox border field has no value",
                    field_origin,
                ));
                failed = true;
                continue;
            };
            match name {
                "color" => match Self::lower_textbox_rgb_color(&value) {
                    Some(rgb) => color = Some(rgb),
                    None => {
                        diagnostics.push(Diagnostic::invalid_textbox_argument(
                            constructor,
                            &qualified,
                            "a `#RRGGBB` color",
                            value.origin(),
                        ));
                        failed = true;
                    }
                },
                "width" => {
                    let length = Self::lower_textbox_positive_length(
                        constructor,
                        &qualified,
                        value,
                        diagnostics,
                    );
                    match length {
                        Some(length) => {
                            let (numerator, denominator, unit) = length.into_parts();
                            match Self::length_to_emu(numerator, denominator, unit) {
                                Some(emu) if emu <= MAX_LINE_WIDTH_EMU => width = Some(length),
                                _ => {
                                    diagnostics.push(Diagnostic::invalid_textbox_argument(
                                        constructor,
                                        &qualified,
                                        "a positive length up to 1584pt",
                                        field_origin,
                                    ));
                                    failed = true;
                                }
                            }
                        }
                        None => failed = true,
                    }
                }
                _ => {
                    diagnostics.push(Diagnostic::unsupported_textbox_argument(
                        &qualified,
                        field_origin,
                    ));
                    failed = true;
                }
            }
        }
        if seen.is_empty() {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                "border",
                "a record with at least `color` or `width`",
                origin,
            ));
            return None;
        }
        if failed {
            return None;
        }
        Some(TextboxBorder::Solid {
            color: color.unwrap_or_else(|| RgbColor::new(0).expect("black is valid")),
            width: width.unwrap_or_else(|| Length::new(3, 4, LengthUnit::Points)),
        })
    }
}
