use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_paragraph<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        paragraph: &Paragraph,
    ) -> Result<(), EmitError> {
        Self::write_paragraph_with_note_reference(xml, package, source, paragraph, None)
    }

    pub(super) fn write_note_paragraph<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        paragraph: &Paragraph,
        reference: crate::lir::NoteReference,
    ) -> Result<(), EmitError> {
        Self::write_paragraph_with_note_reference(xml, package, source, paragraph, Some(reference))
    }

    fn write_paragraph_with_note_reference<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        paragraph: &Paragraph,
        note_reference: Option<crate::lir::NoteReference>,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        let properties = paragraph.properties();
        let direct = properties.direct();
        if properties.style().is_some()
            || properties.outline_level().is_some()
            || properties.numbering().is_some()
            || !direct.is_empty()
            || properties.section().is_some()
        {
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            if let Some(style) = properties.style() {
                let style_id = match style {
                    ParagraphStyleReference::Builtin(BuiltinParagraphStyle::Heading(level)) => {
                        format!("Heading{level}")
                    }
                    ParagraphStyleReference::Custom(id) => {
                        Self::custom_paragraph_style_id(id.value())
                    }
                };
                Self::write_empty_value(xml, "w:pStyle", style_id.as_str())?;
            }
            if let Some(value) = direct.keeps_with_next() {
                Self::write_on_off(xml, "w:keepNext", value)?;
            }
            if let Some(value) = direct.keeps_together() {
                Self::write_on_off(xml, "w:keepLines", value)?;
            }
            if let Some(value) = direct.page_break_before() {
                Self::write_on_off(xml, "w:pageBreakBefore", value)?;
            }
            if let Some(value) = direct.widow_control() {
                Self::write_on_off(xml, "w:widowControl", value)?;
            }
            if let Some(numbering) = properties.numbering() {
                xml.write_event(Event::Start(BytesStart::new("w:numPr")))?;
                let level = numbering.level().value().to_string();
                Self::write_empty_value(xml, "w:ilvl", level.as_str())?;
                let number_id = numbering.number_id().value().to_string();
                Self::write_empty_value(xml, "w:numId", number_id.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:numPr")))?;
            }
            Self::write_paragraph_format_properties(
                xml,
                direct,
                direct.outline_level().or(properties.outline_level()),
            )?;
            if let Some(section) = properties.section() {
                debug_assert_eq!(source, package.main_document_id());
                Self::write_section_properties(xml, package, section)?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        }
        if let Some(reference) = note_reference {
            Self::write_note_reference_marker(xml, reference)?;
        }
        let runs = paragraph.runs();
        let markers = paragraph.range_markers();
        let mut marker_index = 0;
        let mut active_revision = None;
        for run_boundary in 0..=runs.len() {
            while let Some(marker) = markers.get(marker_index) {
                let (marker_boundary, kind) = marker.parts();
                if marker_boundary != run_boundary {
                    break;
                }
                Self::write_range_marker(xml, package, source, kind)?;
                match kind {
                    RangeMarkerKind::RevisionStart(revision) => {
                        debug_assert!(active_revision.is_none());
                        active_revision = Some(revision.kind());
                    }
                    RangeMarkerKind::RevisionEnd(kind) => {
                        debug_assert_eq!(active_revision, Some(*kind));
                        active_revision = None;
                    }
                    RangeMarkerKind::BookmarkStart(_)
                    | RangeMarkerKind::BookmarkEnd(_)
                    | RangeMarkerKind::CommentStart(_)
                    | RangeMarkerKind::CommentEnd(_)
                    | RangeMarkerKind::ContentControlStart(_)
                    | RangeMarkerKind::ContentControlEnd
                    | RangeMarkerKind::HyperlinkStart(_)
                    | RangeMarkerKind::HyperlinkEnd => {}
                }
                marker_index += 1;
            }
            if let Some(run) = runs.get(run_boundary) {
                if active_revision == Some(crate::lir::WordRevisionKind::Delete) {
                    Self::write_deleted_run(xml, package, source, run)?;
                } else {
                    Self::write_run(xml, package, source, run)?;
                }
            }
        }
        debug_assert!(active_revision.is_none());
        debug_assert_eq!(marker_index, markers.len());
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    fn write_range_marker<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        kind: &RangeMarkerKind,
    ) -> io::Result<()> {
        match kind {
            RangeMarkerKind::BookmarkStart(bookmark) => {
                let id = bookmark.id().value().to_string();
                let name = bookmark.name().to_ooxml();
                let mut element = BytesStart::new("w:bookmarkStart");
                element.push_attribute(("w:id", id.as_str()));
                element.push_attribute(("w:name", name.as_str()));
                xml.write_event(Event::Empty(element))
            }
            RangeMarkerKind::BookmarkEnd(bookmark) => {
                let id = bookmark.value().to_string();
                let mut element = BytesStart::new("w:bookmarkEnd");
                element.push_attribute(("w:id", id.as_str()));
                xml.write_event(Event::Empty(element))
            }
            RangeMarkerKind::CommentStart(comment) => {
                let id = comment.value().to_string();
                let mut element = BytesStart::new("w:commentRangeStart");
                element.push_attribute(("w:id", id.as_str()));
                xml.write_event(Event::Empty(element))
            }
            RangeMarkerKind::CommentEnd(comment) => {
                let id = comment.value().to_string();
                let mut end = BytesStart::new("w:commentRangeEnd");
                end.push_attribute(("w:id", id.as_str()));
                xml.write_event(Event::Empty(end))?;
                xml.write_event(Event::Start(BytesStart::new("w:r")))?;
                let mut reference = BytesStart::new("w:commentReference");
                reference.push_attribute(("w:id", id.as_str()));
                xml.write_event(Event::Empty(reference))?;
                xml.write_event(Event::End(BytesEnd::new("w:r")))
            }
            RangeMarkerKind::RevisionStart(revision) => {
                let name = match revision.kind() {
                    crate::lir::WordRevisionKind::Insert => "w:ins",
                    crate::lir::WordRevisionKind::Delete => "w:del",
                };
                let id = revision.id().value().to_string();
                let mut element = BytesStart::new(name);
                element.push_attribute(("w:id", id.as_str()));
                element.push_attribute(("w:author", revision.author()));
                if let Some(date) = revision.date() {
                    element.push_attribute(("w:date", date));
                }
                xml.write_event(Event::Start(element))
            }
            RangeMarkerKind::RevisionEnd(kind) => {
                let name = match kind {
                    crate::lir::WordRevisionKind::Insert => "w:ins",
                    crate::lir::WordRevisionKind::Delete => "w:del",
                };
                xml.write_event(Event::End(BytesEnd::new(name)))
            }
            RangeMarkerKind::ContentControlStart(properties) => {
                xml.write_event(Event::Start(BytesStart::new("w:sdt")))?;
                Self::write_sdt_properties(xml, package, properties)?;
                xml.write_event(Event::Start(BytesStart::new("w:sdtContent")))
            }
            RangeMarkerKind::ContentControlEnd => {
                xml.write_event(Event::End(BytesEnd::new("w:sdtContent")))?;
                xml.write_event(Event::End(BytesEnd::new("w:sdt")))
            }
            RangeMarkerKind::HyperlinkStart(link) => {
                let mut element = BytesStart::new("w:hyperlink");
                if let Some(tooltip) = link.tooltip() {
                    element.push_attribute(("w:tooltip", tooltip.as_str()));
                }
                match link.target() {
                    WordHyperlinkTarget::External(url) => {
                        let relationship_id =
                            format!("rId{}", package.hyperlink_relationship_id(source, url));
                        element.push_attribute(("r:id", relationship_id.as_str()));
                    }
                    WordHyperlinkTarget::Internal(bookmark) => {
                        let anchor = bookmark.to_ooxml();
                        element.push_attribute(("w:anchor", anchor.as_str()));
                    }
                }
                xml.write_event(Event::Start(element))
            }
            RangeMarkerKind::HyperlinkEnd => {
                xml.write_event(Event::End(BytesEnd::new("w:hyperlink")))
            }
        }
    }

    fn write_paragraph_tabs<T: Write>(
        xml: &mut Writer<T>,
        tabs: &[crate::lir::WordTabStop],
    ) -> io::Result<()> {
        if tabs.is_empty() {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:tabs")))?;
        for tab in tabs {
            let alignment = match tab.alignment() {
                WordTabAlignment::Start => "start",
                WordTabAlignment::Center => "center",
                WordTabAlignment::End => "end",
                WordTabAlignment::Decimal => "decimal",
                WordTabAlignment::Bar => "bar",
                WordTabAlignment::Clear => "clear",
            };
            let position = tab.position().value().to_string();
            let mut element = BytesStart::new("w:tab");
            element.push_attribute(("w:val", alignment));
            let leader = match tab.leader() {
                WordTabLeader::None => None,
                WordTabLeader::Dot => Some("dot"),
                WordTabLeader::Hyphen => Some("hyphen"),
                WordTabLeader::Underscore => Some("underscore"),
                WordTabLeader::Heavy => Some("heavy"),
                WordTabLeader::MiddleDot => Some("middleDot"),
            };
            if let Some(leader) = leader {
                element.push_attribute(("w:leader", leader));
            }
            element.push_attribute(("w:pos", position.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tabs")))
    }

    pub(super) fn write_paragraph_format_properties<T: Write>(
        xml: &mut Writer<T>,
        format: &crate::lir::WordParagraphFormat,
        outline_level: Option<WordOutlineLevel>,
    ) -> io::Result<()> {
        if let Some(value) = format.line_numbering() {
            Self::write_on_off(
                xml,
                "w:suppressLineNumbers",
                matches!(value, WordLineNumbering::Suppress),
            )?;
        }
        Self::write_paragraph_borders(xml, format.borders())?;
        if let Some(shading) = format.shading() {
            Self::write_paragraph_shading(xml, shading)?;
        }
        Self::write_paragraph_tabs(xml, format.tabs())?;
        if let Some(value) = format.hyphenation() {
            Self::write_on_off(
                xml,
                "w:suppressAutoHyphens",
                matches!(value, WordHyphenation::None),
            )?;
        }
        if let Some(value) = format.kinsoku() {
            Self::write_on_off(xml, "w:kinsoku", value)?;
        }
        if let Some(value) = format.word_wrap() {
            Self::write_on_off(xml, "w:wordWrap", value)?;
        }
        if let Some(value) = format.overflow_punctuation() {
            Self::write_on_off(xml, "w:overflowPunct", value)?;
        }
        if let Some(value) = format.top_line_punctuation() {
            Self::write_on_off(xml, "w:topLinePunct", value)?;
        }
        if let Some(value) = format.auto_space_latin_asian() {
            Self::write_on_off(xml, "w:autoSpaceDE", value)?;
        }
        if let Some(value) = format.auto_space_asian_numbers() {
            Self::write_on_off(xml, "w:autoSpaceDN", value)?;
        }
        if let Some(value) = format.direction() {
            Self::write_on_off(xml, "w:bidi", matches!(value, WordParagraphDirection::Rtl))?;
        }
        if let Some(value) = format.adjust_right_indent() {
            Self::write_on_off(xml, "w:adjustRightInd", value)?;
        }
        if let Some(value) = format.snap_to_grid() {
            Self::write_on_off(xml, "w:snapToGrid", value)?;
        }
        Self::write_paragraph_spacing(xml, format.spacing())?;
        Self::write_paragraph_indentation(xml, format.indentation())?;
        if let Some(value) = format.contextual_spacing() {
            Self::write_on_off(xml, "w:contextualSpacing", value)?;
        }
        if let Some(alignment) = format.alignment() {
            let value = match alignment {
                WordParagraphAlignment::Left => "left",
                WordParagraphAlignment::Center => "center",
                WordParagraphAlignment::Right => "right",
                WordParagraphAlignment::Justified => "both",
                WordParagraphAlignment::Distributed => "distribute",
            };
            Self::write_empty_value(xml, "w:jc", value)?;
        }
        if let Some(value) = format.text_direction() {
            let value = match value {
                WordTextDirection::Horizontal => "lrTb",
                WordTextDirection::Vertical => "tbRl",
                WordTextDirection::BottomToTop => "btLr",
                WordTextDirection::HorizontalRotated => "lrTbV",
                WordTextDirection::VerticalRotated => "tbRlV",
                WordTextDirection::VerticalLeftToRightRotated => "tbLrV",
            };
            Self::write_empty_value(xml, "w:textDirection", value)?;
        }
        if let Some(value) = format.text_alignment() {
            let value = match value {
                WordTextAlignment::Auto => "auto",
                WordTextAlignment::Top => "top",
                WordTextAlignment::Center => "center",
                WordTextAlignment::Baseline => "baseline",
                WordTextAlignment::Bottom => "bottom",
            };
            Self::write_empty_value(xml, "w:textAlignment", value)?;
        }
        if let Some(level) = outline_level {
            let level = level.value().to_string();
            Self::write_empty_value(xml, "w:outlineLvl", level.as_str())?;
        }
        Ok(())
    }

    fn write_paragraph_borders<T: Write>(
        xml: &mut Writer<T>,
        borders: &crate::lir::WordParagraphBorders,
    ) -> io::Result<()> {
        if borders.is_empty() {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:pBdr")))?;
        for (name, border) in [
            ("w:top", borders.top()),
            ("w:left", borders.left()),
            ("w:bottom", borders.bottom()),
            ("w:right", borders.right()),
            ("w:between", borders.between()),
            ("w:bar", borders.bar()),
        ] {
            if let Some(border) = border {
                Self::write_border_element(xml, name, border)?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new("w:pBdr")))
    }

    pub(super) fn write_border_element<T: Write>(
        xml: &mut Writer<T>,
        name: &'static str,
        border: crate::lir::WordParagraphBorder,
    ) -> io::Result<()> {
        let style = match border.style() {
            WordBorderStyle::None => "none",
            WordBorderStyle::Single => "single",
            WordBorderStyle::Thick => "thick",
            WordBorderStyle::Double => "double",
            WordBorderStyle::Dotted => "dotted",
            WordBorderStyle::Dashed => "dashed",
            WordBorderStyle::DotDash => "dotDash",
            WordBorderStyle::DotDotDash => "dotDotDash",
            WordBorderStyle::Triple => "triple",
            WordBorderStyle::ThinThickSmallGap => "thinThickSmallGap",
            WordBorderStyle::ThickThinSmallGap => "thickThinSmallGap",
            WordBorderStyle::ThinThickThinSmallGap => "thinThickThinSmallGap",
            WordBorderStyle::ThinThickMediumGap => "thinThickMediumGap",
            WordBorderStyle::ThickThinMediumGap => "thickThinMediumGap",
            WordBorderStyle::ThinThickThinMediumGap => "thinThickThinMediumGap",
            WordBorderStyle::ThinThickLargeGap => "thinThickLargeGap",
            WordBorderStyle::ThickThinLargeGap => "thickThinLargeGap",
            WordBorderStyle::ThinThickThinLargeGap => "thinThickThinLargeGap",
            WordBorderStyle::Wave => "wave",
            WordBorderStyle::DoubleWave => "doubleWave",
            WordBorderStyle::DashSmallGap => "dashSmallGap",
            WordBorderStyle::DashDotStroked => "dashDotStroked",
            WordBorderStyle::ThreeDEmboss => "threeDEmboss",
            WordBorderStyle::ThreeDEngrave => "threeDEngrave",
            WordBorderStyle::Outset => "outset",
            WordBorderStyle::Inset => "inset",
        };
        let size = border.size().map(|value| value.value().to_string());
        let space = border.space().map(|value| value.value().to_string());
        let color = border.color().map(|value| match value {
            WordParagraphColor::Rgb(value) => format!("{:06X}", value.value()),
            WordParagraphColor::Auto => "auto".to_owned(),
        });
        let mut element = BytesStart::new(name);
        element.push_attribute(("w:val", style));
        if let Some(value) = size.as_deref() {
            element.push_attribute(("w:sz", value));
        }
        if let Some(value) = space.as_deref() {
            element.push_attribute(("w:space", value));
        }
        if let Some(value) = color.as_deref() {
            element.push_attribute(("w:color", value));
        }
        xml.write_event(Event::Empty(element))
    }

    pub(super) fn write_paragraph_shading<T: Write>(
        xml: &mut Writer<T>,
        shading: crate::lir::WordParagraphShading,
    ) -> io::Result<()> {
        let pattern = match shading.pattern() {
            WordShadingPattern::Clear => "clear",
            WordShadingPattern::Solid => "solid",
            WordShadingPattern::Percent5 => "pct5",
            WordShadingPattern::Percent10 => "pct10",
            WordShadingPattern::Percent20 => "pct20",
            WordShadingPattern::Percent25 => "pct25",
            WordShadingPattern::Percent50 => "pct50",
            WordShadingPattern::Percent75 => "pct75",
        };
        let color = shading.color().map(|value| match value {
            WordParagraphColor::Rgb(value) => format!("{:06X}", value.value()),
            WordParagraphColor::Auto => "auto".to_owned(),
        });
        let fill = shading.fill().map(|value| match value {
            WordParagraphColor::Rgb(value) => format!("{:06X}", value.value()),
            WordParagraphColor::Auto => "auto".to_owned(),
        });
        let mut element = BytesStart::new("w:shd");
        element.push_attribute(("w:val", pattern));
        if let Some(value) = color.as_deref() {
            element.push_attribute(("w:color", value));
        }
        if let Some(value) = fill.as_deref() {
            element.push_attribute(("w:fill", value));
        }
        xml.write_event(Event::Empty(element))
    }

    fn write_paragraph_spacing<T: Write>(
        xml: &mut Writer<T>,
        spacing: crate::lir::WordParagraphSpacing,
    ) -> io::Result<()> {
        if spacing.before().is_none()
            && spacing.before_lines().is_none()
            && spacing.after().is_none()
            && spacing.after_lines().is_none()
            && spacing.line().is_none()
        {
            return Ok(());
        }
        let before = spacing.before().map(|value| value.value().to_string());
        let before_lines = spacing.before_lines().map(|value| value.to_string());
        let after = spacing.after().map(|value| value.value().to_string());
        let after_lines = spacing.after_lines().map(|value| value.to_string());
        let line = spacing.line().map(|value| value.value().to_string());
        let mut element = BytesStart::new("w:spacing");
        if let Some(value) = before.as_deref() {
            element.push_attribute(("w:before", value));
        }
        if let Some(value) = before_lines.as_deref() {
            element.push_attribute(("w:beforeLines", value));
        }
        if let Some(value) = after.as_deref() {
            element.push_attribute(("w:after", value));
        }
        if let Some(value) = after_lines.as_deref() {
            element.push_attribute(("w:afterLines", value));
        }
        if let Some(value) = line.as_deref() {
            element.push_attribute(("w:line", value));
        }
        if let Some(line) = spacing.line() {
            let rule = match line {
                WordLineSpacing::Multiple(_) => "auto",
                WordLineSpacing::Exact(_) => "exact",
                WordLineSpacing::AtLeast(_) => "atLeast",
            };
            element.push_attribute(("w:lineRule", rule));
        }
        xml.write_event(Event::Empty(element))
    }

    fn write_paragraph_indentation<T: Write>(
        xml: &mut Writer<T>,
        indentation: crate::lir::WordParagraphIndentation,
    ) -> io::Result<()> {
        if indentation.start().is_none()
            && indentation.start_chars().is_none()
            && indentation.end().is_none()
            && indentation.end_chars().is_none()
            && indentation.first_line().is_none()
            && indentation.first_line_chars().is_none()
            && indentation.hanging().is_none()
            && indentation.hanging_chars().is_none()
        {
            return Ok(());
        }
        let start = indentation.start().map(|value| value.to_string());
        let start_chars = indentation.start_chars().map(|value| value.to_string());
        let end = indentation.end().map(|value| value.to_string());
        let end_chars = indentation.end_chars().map(|value| value.to_string());
        let hanging = indentation.hanging().map(|value| value.value().to_string());
        let hanging_chars = indentation.hanging_chars().map(|value| value.to_string());
        let first_line = indentation
            .first_line()
            .map(|value| value.value().to_string());
        let first_line_chars = indentation
            .first_line_chars()
            .map(|value| value.to_string());
        let mut element = BytesStart::new("w:ind");
        if let Some(value) = start.as_deref() {
            element.push_attribute(("w:start", value));
        }
        if let Some(value) = start_chars.as_deref() {
            element.push_attribute(("w:startChars", value));
        }
        if let Some(value) = end.as_deref() {
            element.push_attribute(("w:end", value));
        }
        if let Some(value) = end_chars.as_deref() {
            element.push_attribute(("w:endChars", value));
        }
        if let Some(value) = hanging.as_deref() {
            element.push_attribute(("w:hanging", value));
        }
        if let Some(value) = hanging_chars.as_deref() {
            element.push_attribute(("w:hangingChars", value));
        }
        if let Some(value) = first_line.as_deref() {
            element.push_attribute(("w:firstLine", value));
        }
        if let Some(value) = first_line_chars.as_deref() {
            element.push_attribute(("w:firstLineChars", value));
        }
        xml.write_event(Event::Empty(element))
    }
}
