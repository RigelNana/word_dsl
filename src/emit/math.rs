use super::*;

#[derive(Clone, Copy)]
struct MathRunFormatting<'a> {
    font: &'a str,
    font_size: Option<u16>,
    color: Option<u32>,
}

impl<'a> MathRunFormatting<'a> {
    fn from_math_and_run(package: &'a PackagePlan, math: &WordMath, run: &Run) -> Self {
        let font = package.math_font();
        let direct = run.direct_properties();
        let font_size = math
            .font_size()
            .or_else(|| direct.font().size())
            .map(WordFontSize::half_points);
        let color = math
            .color()
            .map(RgbColor::value)
            .or_else(|| match direct.color() {
                Some(WordColorIntent::Rgb(rgb)) => Some(rgb.value()),
                _ => None,
            });
        Self {
            font,
            font_size,
            color,
        }
    }
}

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_math_settings<T: Write>(
        xml: &mut Writer<T>,
        math: &WordMathSettings,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("m:mathPr")))?;
        Self::write_math_val(xml, "m:mathFont", math.font.as_str())?;
        if let Some(brk_bin) = math.break_binary {
            let val = match brk_bin {
                WordMathBreakBinary::Before => "before",
                WordMathBreakBinary::After => "after",
                WordMathBreakBinary::Repeat => "repeat",
            };
            Self::write_math_val(xml, "m:brkBin", val)?;
        }
        if let Some(brk_sub) = math.break_binary_sub {
            let val = match brk_sub {
                WordMathBreakBinarySub::MinusMinus => "--",
                WordMathBreakBinarySub::MinusPlus => "-+",
                WordMathBreakBinarySub::PlusMinus => "+-",
            };
            Self::write_math_val(xml, "m:brkBinSub", val)?;
        }
        if let Some(small_frac) = math.small_frac {
            Self::write_math_val(xml, "m:smallFrac", if small_frac { "1" } else { "0" })?;
        }
        if let Some(disp_def) = math.display_defaults {
            Self::write_math_val(xml, "m:dispDef", if disp_def { "1" } else { "0" })?;
        }
        if let Some(l_margin) = math.left_margin {
            let val = l_margin.value().to_string();
            Self::write_math_val(xml, "m:lMargin", val.as_str())?;
        }
        if let Some(r_margin) = math.right_margin {
            let val = r_margin.value().to_string();
            Self::write_math_val(xml, "m:rMargin", val.as_str())?;
        }
        if let Some(def_jc) = math.default_alignment {
            Self::write_math_val(xml, "m:defJc", Self::math_alignment_val(def_jc))?;
        }
        if let Some(wrap_indent) = math.wrap_indent {
            let val = wrap_indent.value().to_string();
            Self::write_math_val(xml, "m:wrapIndent", val.as_str())?;
        }
        if let Some(int_lim) = math.integral_limits {
            Self::write_math_val(xml, "m:intLim", Self::math_limit_loc_val(int_lim))?;
        }
        if let Some(nary_lim) = math.nary_limits {
            Self::write_math_val(xml, "m:naryLim", Self::math_limit_loc_val(nary_lim))?;
        }
        xml.write_event(Event::End(BytesEnd::new("m:mathPr")))
    }

    pub(super) fn write_word_math<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        math: &WordMath,
        run: &Run,
    ) -> Result<(), EmitError> {
        let fmt = MathRunFormatting::from_math_and_run(package, math, run);
        if math.is_para() {
            xml.write_event(Event::Start(BytesStart::new("m:oMathPara")))?;
            xml.write_event(Event::Start(BytesStart::new("m:oMathParaPr")))?;
            Self::write_math_val(xml, "m:jc", Self::math_alignment_val(math.alignment()))?;
            xml.write_event(Event::End(BytesEnd::new("m:oMathParaPr")))?;
            xml.write_event(Event::Start(BytesStart::new("m:oMath")))?;
            Self::write_omml_nodes(xml, math.nodes(), fmt)?;
            xml.write_event(Event::End(BytesEnd::new("m:oMath")))?;
            xml.write_event(Event::End(BytesEnd::new("m:oMathPara")))?;
        } else {
            xml.write_event(Event::Start(BytesStart::new("m:oMath")))?;
            Self::write_omml_nodes(xml, math.nodes(), fmt)?;
            xml.write_event(Event::End(BytesEnd::new("m:oMath")))?;
        }
        Ok(())
    }

    fn write_omml_nodes<T: Write>(
        xml: &mut Writer<T>,
        nodes: &[OmmlNode],
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        for node in nodes {
            Self::write_omml_node(xml, node, fmt)?;
        }
        Ok(())
    }

    fn write_omml_node<T: Write>(
        xml: &mut Writer<T>,
        node: &OmmlNode,
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        match node {
            OmmlNode::Run(run) => Self::write_omml_run(xml, run, fmt),
            OmmlNode::Fraction {
                kind,
                numerator,
                denominator,
            } => {
                xml.write_event(Event::Start(BytesStart::new("m:f")))?;
                xml.write_event(Event::Start(BytesStart::new("m:fPr")))?;
                match kind {
                    OmmlFractionType::Bar => {}
                    OmmlFractionType::NoBar => Self::write_math_val(xml, "m:type", "noBar")?,
                    OmmlFractionType::Skewed => Self::write_math_val(xml, "m:type", "skw")?,
                }
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:fPr")))?;
                Self::write_omml_container(xml, "m:num", numerator, fmt)?;
                Self::write_omml_container(xml, "m:den", denominator, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:f")))
            }
            OmmlNode::Radical { degree, radicand } => {
                xml.write_event(Event::Start(BytesStart::new("m:rad")))?;
                xml.write_event(Event::Start(BytesStart::new("m:radPr")))?;
                if degree.is_none() {
                    Self::write_math_val(xml, "m:degHide", "1")?;
                }
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:radPr")))?;
                if let Some(deg) = degree {
                    Self::write_omml_container(xml, "m:deg", deg, fmt)?;
                } else {
                    xml.write_event(Event::Empty(BytesStart::new("m:deg")))?;
                }
                Self::write_omml_container(xml, "m:e", radicand, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:rad")))
            }
            OmmlNode::Subscript { base, subscript } => {
                xml.write_event(Event::Start(BytesStart::new("m:sSub")))?;
                xml.write_event(Event::Start(BytesStart::new("m:sSubPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSubPr")))?;
                Self::write_omml_container(xml, "m:e", base, fmt)?;
                Self::write_omml_container(xml, "m:sub", subscript, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSub")))
            }
            OmmlNode::Superscript { base, superscript } => {
                xml.write_event(Event::Start(BytesStart::new("m:sSup")))?;
                xml.write_event(Event::Start(BytesStart::new("m:sSupPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSupPr")))?;
                Self::write_omml_container(xml, "m:e", base, fmt)?;
                Self::write_omml_container(xml, "m:sup", superscript, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSup")))
            }
            OmmlNode::SubSuperscript {
                base,
                subscript,
                superscript,
            } => {
                xml.write_event(Event::Start(BytesStart::new("m:sSubSup")))?;
                xml.write_event(Event::Start(BytesStart::new("m:sSubSupPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSubSupPr")))?;
                Self::write_omml_container(xml, "m:e", base, fmt)?;
                Self::write_omml_container(xml, "m:sub", subscript, fmt)?;
                Self::write_omml_container(xml, "m:sup", superscript, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:sSubSup")))
            }
            OmmlNode::Nary {
                chr,
                lim_loc,
                grow,
                subscript,
                superscript,
                body,
            } => {
                xml.write_event(Event::Start(BytesStart::new("m:nary")))?;
                xml.write_event(Event::Start(BytesStart::new("m:naryPr")))?;
                Self::write_math_val(xml, "m:chr", chr.as_str())?;
                Self::write_math_val(xml, "m:limLoc", Self::math_limit_loc_val(*lim_loc))?;
                if *grow {
                    Self::write_math_val(xml, "m:grow", "1")?;
                }
                if subscript.is_none() {
                    Self::write_math_val(xml, "m:subHide", "1")?;
                }
                if superscript.is_none() {
                    Self::write_math_val(xml, "m:supHide", "1")?;
                }
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:naryPr")))?;
                if let Some(sub) = subscript {
                    Self::write_omml_container(xml, "m:sub", sub, fmt)?;
                } else {
                    xml.write_event(Event::Empty(BytesStart::new("m:sub")))?;
                }
                if let Some(sup) = superscript {
                    Self::write_omml_container(xml, "m:sup", sup, fmt)?;
                } else {
                    xml.write_event(Event::Empty(BytesStart::new("m:sup")))?;
                }
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:nary")))
            }
            OmmlNode::Delimiter { open, close, body } => {
                xml.write_event(Event::Start(BytesStart::new("m:d")))?;
                xml.write_event(Event::Start(BytesStart::new("m:dPr")))?;
                Self::write_math_val(xml, "m:begChr", open.as_ref().map_or("", Text::as_str))?;
                Self::write_math_val(xml, "m:endChr", close.as_ref().map_or("", Text::as_str))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:dPr")))?;
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:d")))
            }
            OmmlNode::Function { name, argument } => {
                xml.write_event(Event::Start(BytesStart::new("m:func")))?;
                xml.write_event(Event::Start(BytesStart::new("m:funcPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:funcPr")))?;
                Self::write_omml_container(xml, "m:fName", name, fmt)?;
                Self::write_omml_container(xml, "m:e", argument, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:func")))
            }
            OmmlNode::LimitLow { base, limit } => {
                xml.write_event(Event::Start(BytesStart::new("m:limLow")))?;
                xml.write_event(Event::Start(BytesStart::new("m:limLowPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:limLowPr")))?;
                Self::write_omml_container(xml, "m:e", base, fmt)?;
                Self::write_omml_container(xml, "m:lim", limit, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:limLow")))
            }
            OmmlNode::LimitUpp { base, limit } => {
                xml.write_event(Event::Start(BytesStart::new("m:limUpp")))?;
                xml.write_event(Event::Start(BytesStart::new("m:limUppPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:limUppPr")))?;
                Self::write_omml_container(xml, "m:e", base, fmt)?;
                Self::write_omml_container(xml, "m:lim", limit, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:limUpp")))
            }
            OmmlNode::Accent { chr, body } => {
                xml.write_event(Event::Start(BytesStart::new("m:acc")))?;
                xml.write_event(Event::Start(BytesStart::new("m:accPr")))?;
                Self::write_math_val(xml, "m:chr", chr.as_str())?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:accPr")))?;
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:acc")))
            }
            OmmlNode::Bar { position, body } => {
                xml.write_event(Event::Start(BytesStart::new("m:bar")))?;
                xml.write_event(Event::Start(BytesStart::new("m:barPr")))?;
                Self::write_math_val(xml, "m:pos", Self::math_bar_pos_val(*position))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:barPr")))?;
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:bar")))
            }
            OmmlNode::GroupChar {
                chr,
                position,
                vert_jc,
                body,
            } => {
                xml.write_event(Event::Start(BytesStart::new("m:groupChr")))?;
                xml.write_event(Event::Start(BytesStart::new("m:groupChrPr")))?;
                Self::write_math_val(xml, "m:chr", chr.as_str())?;
                Self::write_math_val(xml, "m:pos", Self::math_bar_pos_val(*position))?;
                Self::write_math_val(xml, "m:vertJc", Self::math_bar_pos_val(*vert_jc))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:groupChrPr")))?;
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:groupChr")))
            }
            OmmlNode::Matrix { rows, col_align } => {
                let col_count = rows.first().map_or(1, Vec::len).max(1);
                xml.write_event(Event::Start(BytesStart::new("m:m")))?;
                xml.write_event(Event::Start(BytesStart::new("m:mPr")))?;
                xml.write_event(Event::Start(BytesStart::new("m:mcs")))?;
                xml.write_event(Event::Start(BytesStart::new("m:mc")))?;
                xml.write_event(Event::Start(BytesStart::new("m:mcPr")))?;
                let count_str = col_count.to_string();
                Self::write_math_val(xml, "m:count", count_str.as_str())?;
                let align_str = match col_align {
                    OmmlMatrixAlign::Left => "left",
                    OmmlMatrixAlign::Center => "center",
                };
                Self::write_math_val(xml, "m:mcJc", align_str)?;
                xml.write_event(Event::End(BytesEnd::new("m:mcPr")))?;
                xml.write_event(Event::End(BytesEnd::new("m:mc")))?;
                xml.write_event(Event::End(BytesEnd::new("m:mcs")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:mPr")))?;
                for row in rows {
                    xml.write_event(Event::Start(BytesStart::new("m:mr")))?;
                    for cell in row {
                        Self::write_omml_container(xml, "m:e", cell, fmt)?;
                    }
                    xml.write_event(Event::End(BytesEnd::new("m:mr")))?;
                }
                xml.write_event(Event::End(BytesEnd::new("m:m")))
            }
            OmmlNode::EquationArray { rows } => {
                xml.write_event(Event::Start(BytesStart::new("m:eqArr")))?;
                xml.write_event(Event::Start(BytesStart::new("m:eqArrPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:eqArrPr")))?;
                for row in rows {
                    Self::write_omml_container(xml, "m:e", row, fmt)?;
                }
                xml.write_event(Event::End(BytesEnd::new("m:eqArr")))
            }
            OmmlNode::BorderBox { body } => {
                xml.write_event(Event::Start(BytesStart::new("m:borderBox")))?;
                xml.write_event(Event::Start(BytesStart::new("m:borderBoxPr")))?;
                Self::write_math_ctrl_pr(xml, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:borderBoxPr")))?;
                Self::write_omml_container(xml, "m:e", body, fmt)?;
                xml.write_event(Event::End(BytesEnd::new("m:borderBox")))
            }
        }
    }

    fn write_omml_container<T: Write>(
        xml: &mut Writer<T>,
        name: &str,
        nodes: &[OmmlNode],
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        if nodes.is_empty() {
            return xml.write_event(Event::Empty(BytesStart::new(name)));
        }
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        Self::write_omml_nodes(xml, nodes, fmt)?;
        xml.write_event(Event::End(BytesEnd::new(name)))
    }

    fn write_omml_run<T: Write>(
        xml: &mut Writer<T>,
        run: &OmmlRun,
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("m:r")))?;
        if run.normal || run.script.is_some() || run.style.is_some() || run.align {
            xml.write_event(Event::Start(BytesStart::new("m:rPr")))?;
            if run.normal {
                xml.write_event(Event::Empty(BytesStart::new("m:nor")))?;
            }
            if let Some(script) = run.script {
                let val = match script {
                    OmmlScript::Script => "script",
                    OmmlScript::Fraktur => "fraktur",
                    OmmlScript::DoubleStruck => "double-struck",
                    OmmlScript::SansSerif => "sans-serif",
                    OmmlScript::Monospace => "monospace",
                };
                Self::write_math_val(xml, "m:scr", val)?;
            }
            if let Some(style) = run.style {
                let val = match style {
                    OmmlStyle::Plain => "p",
                    OmmlStyle::Bold => "b",
                    OmmlStyle::Italic => "i",
                    OmmlStyle::BoldItalic => "bi",
                };
                Self::write_math_val(xml, "m:sty", val)?;
            }
            if run.align {
                xml.write_event(Event::Empty(BytesStart::new("m:aln")))?;
            }
            xml.write_event(Event::End(BytesEnd::new("m:rPr")))?;
        }
        Self::write_math_word_rpr(xml, fmt)?;
        let mut t = BytesStart::new("m:t");
        if run.text.preserves_space() {
            t.push_attribute(("xml:space", "preserve"));
        }
        xml.write_event(Event::Start(t))?;
        xml.write_event(Event::Text(BytesText::new(run.text.as_str())))?;
        xml.write_event(Event::End(BytesEnd::new("m:t")))?;
        xml.write_event(Event::End(BytesEnd::new("m:r")))
    }

    fn write_math_ctrl_pr<T: Write>(
        xml: &mut Writer<T>,
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("m:ctrlPr")))?;
        Self::write_math_word_rpr(xml, fmt)?;
        xml.write_event(Event::End(BytesEnd::new("m:ctrlPr")))
    }

    fn write_math_word_rpr<T: Write>(
        xml: &mut Writer<T>,
        fmt: MathRunFormatting<'_>,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
        let mut fonts = BytesStart::new("w:rFonts");
        fonts.push_attribute(("w:ascii", fmt.font));
        fonts.push_attribute(("w:hAnsi", fmt.font));
        xml.write_event(Event::Empty(fonts))?;
        if let Some(rgb) = fmt.color {
            let hex = format!("{rgb:06X}");
            Self::write_empty_value(xml, "w:color", hex.as_str())?;
        }
        if let Some(sz) = fmt.font_size {
            let val = sz.to_string();
            Self::write_empty_value(xml, "w:sz", val.as_str())?;
            Self::write_empty_value(xml, "w:szCs", val.as_str())?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:rPr")))
    }

    fn write_math_val<T: Write>(xml: &mut Writer<T>, name: &str, val: &str) -> io::Result<()> {
        let mut element = BytesStart::new(name);
        element.push_attribute(("m:val", val));
        xml.write_event(Event::Empty(element))
    }

    const fn math_alignment_val(alignment: WordMathAlignment) -> &'static str {
        match alignment {
            WordMathAlignment::Center => "center",
            WordMathAlignment::CenterGroup => "centerGroup",
            WordMathAlignment::Left => "left",
            WordMathAlignment::Right => "right",
        }
    }

    const fn math_limit_loc_val(loc: WordMathLimitLocation) -> &'static str {
        match loc {
            WordMathLimitLocation::SubSup => "subSup",
            WordMathLimitLocation::UnderOver => "undOvr",
        }
    }

    const fn math_bar_pos_val(pos: OmmlBarPosition) -> &'static str {
        match pos {
            OmmlBarPosition::Top => "top",
            OmmlBarPosition::Bottom => "bot",
        }
    }
}
