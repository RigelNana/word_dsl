use crate::math::{
    FractionKind, MathAlignment, MathAtomKind, MathBarPosition, MathBreakBinary,
    MathBreakBinarySub, MathExpr, MathGroupCharKind, MathLimitLocation, MathNode, MathStyle,
    NaryLimitPlacement,
};

use super::*;

impl MirLower {
    pub(super) fn lower_math_settings(
        settings: mir::WordMathSettings,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> WordMathSettings {
        let font = settings
            .font
            .and_then(|value| Self::lower_property_text(value, origin, diagnostics))
            .unwrap_or_else(|| {
                Text::new("Cambria Math".to_owned()).expect("Cambria Math is valid XML text")
            });
        WordMathSettings {
            font,
            break_binary: settings.break_binary.map(|v| match v {
                MathBreakBinary::Before => WordMathBreakBinary::Before,
                MathBreakBinary::After => WordMathBreakBinary::After,
                MathBreakBinary::Repeat => WordMathBreakBinary::Repeat,
            }),
            break_binary_sub: settings.break_binary_sub.map(|v| match v {
                MathBreakBinarySub::MinusMinus => WordMathBreakBinarySub::MinusMinus,
                MathBreakBinarySub::MinusPlus => WordMathBreakBinarySub::MinusPlus,
                MathBreakBinarySub::PlusMinus => WordMathBreakBinarySub::PlusMinus,
            }),
            small_frac: settings.small_frac,
            display_defaults: settings.display_defaults,
            left_margin: settings
                .left_margin
                .map(|t| Twips::from_validated(t.value())),
            right_margin: settings
                .right_margin
                .map(|t| Twips::from_validated(t.value())),
            default_alignment: settings.default_alignment.map(Self::lower_math_alignment),
            wrap_indent: settings
                .wrap_indent
                .map(|t| Twips::from_validated(t.value())),
            integral_limits: settings
                .integral_limits
                .map(Self::lower_math_limit_location),
            nary_limits: settings.nary_limits.map(Self::lower_math_limit_location),
        }
    }

    pub(super) fn lower_mir_math(
        math: mir::MirMath,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordMath> {
        let (expression, display, is_para, alignment, font_size, color) = math.into_parts();
        let nodes = Self::lower_math_expr(expression, display, origin, diagnostics)?;
        Some(WordMath::new(
            nodes,
            is_para,
            Self::lower_math_alignment(alignment),
            font_size.map(|s| WordFontSize::from_validated(s.half_points())),
            color.map(|c| RgbColor::from_validated(c.value())),
        ))
    }

    const fn lower_math_alignment(alignment: MathAlignment) -> WordMathAlignment {
        match alignment {
            MathAlignment::Center => WordMathAlignment::Center,
            MathAlignment::CenterGroup => WordMathAlignment::CenterGroup,
            MathAlignment::Left => WordMathAlignment::Left,
            MathAlignment::Right => WordMathAlignment::Right,
        }
    }

    const fn lower_math_limit_location(loc: MathLimitLocation) -> WordMathLimitLocation {
        match loc {
            MathLimitLocation::SubSup => WordMathLimitLocation::SubSup,
            MathLimitLocation::UnderOver => WordMathLimitLocation::UnderOver,
        }
    }

    fn lower_math_text(
        raw: String,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Text> {
        match Text::new(raw) {
            Ok(text) => Some(text),
            Err(error) => {
                diagnostics.push(Diagnostic::invalid_xml_character(error.character(), origin));
                None
            }
        }
    }

    fn lower_math_expr(
        expr: MathExpr,
        display: bool,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Vec<OmmlNode>> {
        let mut out: Vec<OmmlNode> = Vec::new();
        let mut pending_align = false;
        Self::lower_math_nodes(
            expr.into_nodes(),
            display,
            &mut pending_align,
            &mut out,
            origin,
            diagnostics,
        )?;
        Some(out)
    }

    fn lower_math_nodes(
        nodes: Vec<MathNode>,
        display: bool,
        pending_align: &mut bool,
        out: &mut Vec<OmmlNode>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<()> {
        for node in nodes {
            match node {
                MathNode::AlignMarker => {
                    *pending_align = true;
                }
                MathNode::Atom { text, kind, style } => {
                    let align = std::mem::take(pending_align);
                    let (normal, script, omml_style) = Self::resolve_run_style(kind, style);
                    let validated = Self::lower_math_text(text, origin, diagnostics)?;
                    Self::push_omml_run(
                        out,
                        OmmlRun {
                            text: validated,
                            normal,
                            script,
                            style: omml_style,
                            align,
                        },
                    );
                }
                MathNode::Group(inner) => {
                    Self::lower_math_nodes(
                        inner.into_nodes(),
                        display,
                        pending_align,
                        out,
                        origin,
                        diagnostics,
                    )?;
                }
                MathNode::Fraction {
                    numerator,
                    denominator,
                    kind,
                } => {
                    let num = Self::lower_math_expr(numerator, display, origin, diagnostics)?;
                    let den = Self::lower_math_expr(denominator, display, origin, diagnostics)?;
                    let kind = match kind {
                        FractionKind::Bar => OmmlFractionType::Bar,
                        FractionKind::NoBar => OmmlFractionType::NoBar,
                        FractionKind::Skewed => OmmlFractionType::Skewed,
                    };
                    out.push(OmmlNode::Fraction {
                        kind,
                        numerator: num,
                        denominator: den,
                    });
                }
                MathNode::Radical { radicand, degree } => {
                    let rad = Self::lower_math_expr(radicand, display, origin, diagnostics)?;
                    let deg = match degree {
                        Some(d) => Some(Self::lower_math_expr(d, false, origin, diagnostics)?),
                        None => None,
                    };
                    out.push(OmmlNode::Radical {
                        degree: deg,
                        radicand: rad,
                    });
                }
                MathNode::Script {
                    base,
                    subscript,
                    superscript,
                } => {
                    let base = Self::lower_math_expr(base, display, origin, diagnostics)?;
                    let sub = match subscript {
                        Some(s) => Some(Self::lower_math_expr(s, false, origin, diagnostics)?),
                        None => None,
                    };
                    let sup = match superscript {
                        Some(s) => Some(Self::lower_math_expr(s, false, origin, diagnostics)?),
                        None => None,
                    };
                    match (sub, sup) {
                        (Some(subscript), Some(superscript)) => {
                            out.push(OmmlNode::SubSuperscript {
                                base,
                                subscript,
                                superscript,
                            })
                        }
                        (Some(subscript), None) => {
                            out.push(OmmlNode::Subscript { base, subscript })
                        }
                        (None, Some(superscript)) => {
                            out.push(OmmlNode::Superscript { base, superscript })
                        }
                        (None, None) => out.extend(base),
                    }
                }
                MathNode::Nary {
                    kind,
                    subscript,
                    superscript,
                    body,
                    limits,
                } => {
                    let chr = Text::new(kind.symbol().to_owned())
                        .expect("n-ary operator symbol is valid XML text");
                    let lim_loc = match limits {
                        NaryLimitPlacement::UnderOver => WordMathLimitLocation::UnderOver,
                        NaryLimitPlacement::SubSup => WordMathLimitLocation::SubSup,
                        NaryLimitPlacement::Default => {
                            if kind.is_integral() || !display {
                                WordMathLimitLocation::SubSup
                            } else {
                                WordMathLimitLocation::UnderOver
                            }
                        }
                    };
                    let sub = match subscript {
                        Some(s) => Some(Self::lower_math_expr(s, false, origin, diagnostics)?),
                        None => None,
                    };
                    let sup = match superscript {
                        Some(s) => Some(Self::lower_math_expr(s, false, origin, diagnostics)?),
                        None => None,
                    };
                    let body = Self::lower_math_expr(body, display, origin, diagnostics)?;
                    out.push(OmmlNode::Nary {
                        chr,
                        lim_loc,
                        grow: true,
                        subscript: sub,
                        superscript: sup,
                        body,
                    });
                }
                MathNode::Delimiter { open, close, body } => {
                    let open = match open {
                        Some(s) => Some(Self::lower_math_text(s, origin, diagnostics)?),
                        None => None,
                    };
                    let close = match close {
                        Some(s) => Some(Self::lower_math_text(s, origin, diagnostics)?),
                        None => None,
                    };
                    let body = Self::lower_math_expr(body, display, origin, diagnostics)?;
                    out.push(OmmlNode::Delimiter { open, close, body });
                }
                MathNode::Function { name, argument } => {
                    let name = Self::lower_math_expr(name, display, origin, diagnostics)?;
                    let argument = Self::lower_math_expr(argument, display, origin, diagnostics)?;
                    out.push(OmmlNode::Function { name, argument });
                }
                MathNode::Limit {
                    base,
                    limit,
                    is_upper,
                } => {
                    let base = Self::lower_math_expr(base, display, origin, diagnostics)?;
                    let limit = Self::lower_math_expr(limit, false, origin, diagnostics)?;
                    if is_upper {
                        out.push(OmmlNode::LimitUpp { base, limit });
                    } else {
                        out.push(OmmlNode::LimitLow { base, limit });
                    }
                }
                MathNode::Accent { kind, body } => {
                    let chr = Text::new(kind.combining_char().to_owned())
                        .expect("combining accent is valid XML text");
                    let body = Self::lower_math_expr(body, display, origin, diagnostics)?;
                    out.push(OmmlNode::Accent { chr, body });
                }
                MathNode::Bar { position, body } => {
                    let position = match position {
                        MathBarPosition::Top => OmmlBarPosition::Top,
                        MathBarPosition::Bottom => OmmlBarPosition::Bottom,
                    };
                    let body = Self::lower_math_expr(body, display, origin, diagnostics)?;
                    out.push(OmmlNode::Bar { position, body });
                }
                MathNode::GroupChar {
                    kind,
                    body,
                    annotation,
                } => {
                    let chr = Text::new(kind.symbol().to_owned())
                        .expect("group char symbol is valid XML text");
                    let (position, vert_jc, is_upper) = match kind {
                        MathGroupCharKind::Overbrace => {
                            (OmmlBarPosition::Top, OmmlBarPosition::Bottom, true)
                        }
                        MathGroupCharKind::Underbrace => {
                            (OmmlBarPosition::Bottom, OmmlBarPosition::Top, false)
                        }
                    };
                    let body = Self::lower_math_expr(body, display, origin, diagnostics)?;
                    let group_node = OmmlNode::GroupChar {
                        chr,
                        position,
                        vert_jc,
                        body,
                    };
                    if let Some(note) = annotation {
                        let limit = Self::lower_math_expr(note, false, origin, diagnostics)?;
                        if is_upper {
                            out.push(OmmlNode::LimitUpp {
                                base: vec![group_node],
                                limit,
                            });
                        } else {
                            out.push(OmmlNode::LimitLow {
                                base: vec![group_node],
                                limit,
                            });
                        }
                    } else {
                        out.push(group_node);
                    }
                }
                MathNode::Matrix { rows, open, close } => {
                    let matrix = Self::lower_matrix_rows(
                        rows,
                        OmmlMatrixAlign::Center,
                        display,
                        origin,
                        diagnostics,
                    )?;
                    if open.is_some() || close.is_some() {
                        let open = match open {
                            Some(s) => Some(Self::lower_math_text(s, origin, diagnostics)?),
                            None => None,
                        };
                        let close = match close {
                            Some(s) => Some(Self::lower_math_text(s, origin, diagnostics)?),
                            None => None,
                        };
                        out.push(OmmlNode::Delimiter {
                            open,
                            close,
                            body: vec![matrix],
                        });
                    } else {
                        out.push(matrix);
                    }
                }
                MathNode::Cases { rows } => {
                    let matrix = Self::lower_matrix_rows(
                        rows,
                        OmmlMatrixAlign::Left,
                        display,
                        origin,
                        diagnostics,
                    )?;
                    let open = Text::new("{".to_owned()).expect("brace is valid XML text");
                    out.push(OmmlNode::Delimiter {
                        open: Some(open),
                        close: None,
                        body: vec![matrix],
                    });
                }
                MathNode::Aligned { rows } => {
                    let mut lowered_rows = Vec::with_capacity(rows.len());
                    for row in rows {
                        lowered_rows.push(Self::lower_math_expr(
                            row,
                            display,
                            origin,
                            diagnostics,
                        )?);
                    }
                    out.push(OmmlNode::EquationArray { rows: lowered_rows });
                }
                MathNode::Boxed(inner) => {
                    let body = Self::lower_math_expr(inner, display, origin, diagnostics)?;
                    out.push(OmmlNode::BorderBox { body });
                }
            }
        }
        Some(())
    }

    fn lower_matrix_rows(
        rows: Vec<Vec<MathExpr>>,
        col_align: OmmlMatrixAlign,
        display: bool,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<OmmlNode> {
        let max_cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let mut lowered_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let mut lowered_row = Vec::with_capacity(max_cols);
            for cell in row {
                lowered_row.push(Self::lower_math_expr(cell, display, origin, diagnostics)?);
            }
            while lowered_row.len() < max_cols {
                lowered_row.push(Vec::new());
            }
            lowered_rows.push(lowered_row);
        }
        Some(OmmlNode::Matrix {
            rows: lowered_rows,
            col_align,
        })
    }

    const fn resolve_run_style(
        kind: MathAtomKind,
        style: MathStyle,
    ) -> (bool, Option<OmmlScript>, Option<OmmlStyle>) {
        match style {
            MathStyle::Default => match kind {
                MathAtomKind::Identifier => (false, None, None),
                MathAtomKind::Text => (true, None, Some(OmmlStyle::Plain)),
                _ => (false, None, Some(OmmlStyle::Plain)),
            },
            MathStyle::Roman => (false, None, Some(OmmlStyle::Plain)),
            MathStyle::Text => (true, None, Some(OmmlStyle::Plain)),
            MathStyle::Italic => (false, None, Some(OmmlStyle::Italic)),
            MathStyle::Bold => (false, None, Some(OmmlStyle::Bold)),
            MathStyle::BoldItalic => (false, None, Some(OmmlStyle::BoldItalic)),
            MathStyle::DoubleStruck => (
                false,
                Some(OmmlScript::DoubleStruck),
                Some(OmmlStyle::Plain),
            ),
            MathStyle::Script => (false, Some(OmmlScript::Script), Some(OmmlStyle::Plain)),
            MathStyle::Fraktur => (false, Some(OmmlScript::Fraktur), Some(OmmlStyle::Plain)),
            MathStyle::SansSerif => (false, Some(OmmlScript::SansSerif), Some(OmmlStyle::Plain)),
            MathStyle::Monospace => (false, Some(OmmlScript::Monospace), Some(OmmlStyle::Plain)),
        }
    }

    fn push_omml_run(out: &mut Vec<OmmlNode>, run: OmmlRun) {
        if !run.align
            && let Some(OmmlNode::Run(prev)) = out.last_mut()
            && prev.normal == run.normal
            && prev.script == run.script
            && prev.style == run.style
        {
            let mut merged = prev.text.as_str().to_owned();
            merged.push_str(run.text.as_str());
            prev.text = Text::new(merged).expect("concatenation of valid XML Text is valid");
            return;
        }
        out.push(OmmlNode::Run(run));
    }
}
