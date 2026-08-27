use super::*;

/// Largest EMU value accepted by `wp:extent` and `wps:bodyPr` insets
/// (both are 32-bit signed quantities in the OOXML schemas).
const MAX_TEXTBOX_EMU: u128 = i32::MAX as u128;

impl SurfaceDesugar {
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

        let blocks = Self::lower_blocks(
            textbox.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::TextBox,
            diagnostics,
        );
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
        let expected = "a nonnegative absolute length or a `(top:, right:, bottom:, left:)` record";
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

    /// `wrap_margins: (top: ..., right: ..., bottom: ..., left: ...)` — any subset of the
    /// four sides is accepted and the missing sides default to zero.
    fn lower_textbox_wrap_margins(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxMargins> {
        let expected = "a `(top:, right:, bottom:, left:)` record of nonnegative lengths";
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
        const EXPECTED: &str = "one of `page`, `margin`, `column`, or `character`";
        let origin = expression.origin();
        let value = match Self::textbox_scalar(
            constructor,
            "horizontal_relative_to",
            EXPECTED,
            expression,
            diagnostics,
        ) {
            Some("page") => TextboxHorizontalRelativeTo::Page,
            Some("margin") => TextboxHorizontalRelativeTo::Margin,
            Some("column") => TextboxHorizontalRelativeTo::Column,
            Some("character") => TextboxHorizontalRelativeTo::Character,
            _ => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    "horizontal_relative_to",
                    EXPECTED,
                    origin,
                ));
                return None;
            }
        };
        Some(value)
    }

    fn lower_textbox_vertical_relative(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxVerticalRelativeTo> {
        const EXPECTED: &str = "one of `page`, `margin`, `paragraph`, or `line`";
        let origin = expression.origin();
        let value = match Self::textbox_scalar(
            constructor,
            "vertical_relative_to",
            EXPECTED,
            expression,
            diagnostics,
        ) {
            Some("page") => TextboxVerticalRelativeTo::Page,
            Some("margin") => TextboxVerticalRelativeTo::Margin,
            Some("paragraph") => TextboxVerticalRelativeTo::Paragraph,
            Some("line") => TextboxVerticalRelativeTo::Line,
            _ => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    "vertical_relative_to",
                    EXPECTED,
                    origin,
                ));
                return None;
            }
        };
        Some(value)
    }

    fn lower_textbox_wrap(
        constructor: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextboxWrap> {
        const EXPECTED: &str = concat!(
            "one of `none`, `square`, `tight`, `through`, `top_and_bottom`, ",
            "`behind_text`, or `in_front_of_text`"
        );
        let origin = expression.origin();
        let value =
            match Self::textbox_scalar(constructor, "wrap", EXPECTED, expression, diagnostics) {
                Some("none") => TextboxWrap::None,
                Some("square") => TextboxWrap::Square,
                Some("tight") => TextboxWrap::Tight,
                Some("through") => TextboxWrap::Through,
                Some("top_and_bottom") => TextboxWrap::TopAndBottom,
                Some("behind_text") => TextboxWrap::BehindText,
                Some("in_front_of_text") => TextboxWrap::InFrontOfText,
                _ => {
                    diagnostics.push(Diagnostic::invalid_textbox_argument(
                        constructor,
                        "wrap",
                        EXPECTED,
                        origin,
                    ));
                    return None;
                }
            };
        Some(value)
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
        let value = match Self::textbox_scalar(constructor, name, EXPECTED, expression, diagnostics)
        {
            Some("true") => true,
            Some("false") => false,
            _ => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    name,
                    EXPECTED,
                    origin,
                ));
                return None;
            }
        };
        Some(value)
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

    fn textbox_scalar(
        constructor: &str,
        name: &str,
        expected: &str,
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<&'static str> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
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
        if !matches!(
            token.kind(),
            syntax::SyntaxKind::Identifier | syntax::SyntaxKind::NoneKeyword
        ) {
            diagnostics.push(Diagnostic::invalid_textbox_argument(
                constructor,
                name,
                expected,
                origin,
            ));
            return None;
        }
        match token.text() {
            "page" => Some("page"),
            "margin" => Some("margin"),
            "column" => Some("column"),
            "character" => Some("character"),
            "paragraph" => Some("paragraph"),
            "line" => Some("line"),
            "none" => Some("none"),
            "square" => Some("square"),
            "tight" => Some("tight"),
            "through" => Some("through"),
            "top_and_bottom" => Some("top_and_bottom"),
            "behind_text" => Some("behind_text"),
            "in_front_of_text" => Some("in_front_of_text"),
            "true" => Some("true"),
            "false" => Some("false"),
            _ => {
                diagnostics.push(Diagnostic::invalid_textbox_argument(
                    constructor,
                    name,
                    expected,
                    origin,
                ));
                None
            }
        }
    }
}
