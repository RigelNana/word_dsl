use super::*;

#[test]
fn direct_paragraph_format_emits_deterministic_schema_valid_word_properties()
-> Result<(), Box<dyn Error>> {
    let source = r#"---
style body: paragraph {
  keep_with_next: true
  keep_together: false
}
---

@document {
  @p(
    style: styles.body,
    alignment: .justified,
    indentation: { start: 24pt, end: 12pt, first_line: 18pt },
    spacing: { before: 6pt, after: 9pt, line: { multiple: 1.5 } },
    keep_with_next: false,
    keep_together: true,
    widow_control: false,
    page_break_before: true,
    tabs: [
      { position: 1in },
      { position: 2in, alignment: .center, leader: .dot },
      { position: 3in, alignment: .decimal, leader: .middle_dot }
    ]
  ) [Formatted paragraph]
}
"#;
    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains(concat!(
        "<w:pPr><w:pStyle w:val=\"DslParagraph1\"/>",
        "<w:keepNext w:val=\"0\"/><w:keepLines/><w:pageBreakBefore/>",
        "<w:widowControl w:val=\"0\"/><w:tabs>",
        "<w:tab w:val=\"start\" w:pos=\"1440\"/>",
        "<w:tab w:val=\"center\" w:leader=\"dot\" w:pos=\"2880\"/>",
        "<w:tab w:val=\"decimal\" w:leader=\"middleDot\" w:pos=\"4320\"/>",
        "</w:tabs><w:spacing w:before=\"120\" w:after=\"180\" ",
        "w:line=\"360\" w:lineRule=\"auto\"/>",
        "<w:ind w:start=\"480\" w:end=\"240\" w:firstLine=\"360\"/>",
        "<w:jc w:val=\"both\"/></w:pPr>",
    )));

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains("<w:keepNext/><w:keepLines w:val=\"0\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn paragraph_line_rules_hanging_indents_and_tab_variants_map_to_word_values()
-> Result<(), Box<dyn Error>> {
    let source = r#"@document {
  @p(
    alignment: .left,
    indentation: { hanging: 12pt },
    spacing: { line: { exact: 14pt } },
    tabs: [
      { position: 1in, alignment: .end, leader: .hyphen },
      { position: 2in, alignment: .bar, leader: .underscore },
      { position: 3in, alignment: .clear, leader: .heavy }
    ]
  ) [Exact]
  @p(alignment: .center, spacing: { line: { at_least: 15pt } }) [At least]
  @p(alignment: .right) [Right]
}
"#;
    let compiled = CompiledDocx::compile(source)?;
    let xml = compiled.main_document_xml();
    assert!(xml.contains(concat!(
        "<w:tabs>",
        "<w:tab w:val=\"end\" w:leader=\"hyphen\" w:pos=\"1440\"/>",
        "<w:tab w:val=\"bar\" w:leader=\"underscore\" w:pos=\"2880\"/>",
        "<w:tab w:val=\"clear\" w:leader=\"heavy\" w:pos=\"4320\"/>",
        "</w:tabs><w:spacing w:line=\"280\" w:lineRule=\"exact\"/>",
        "<w:ind w:hanging=\"240\"/><w:jc w:val=\"left\"/>",
    )));
    assert!(
        xml.contains("<w:spacing w:line=\"300\" w:lineRule=\"atLeast\"/><w:jc w:val=\"center\"/>")
    );
    assert!(xml.contains("<w:pPr><w:jc w:val=\"right\"/></w:pPr>"));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_paragraph_format_reports_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@p(alignment: .left, alignment: .right) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "@p(border: .none) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
        (
            "@p(alignment: .middle) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { first_line: 12pt, hanging: 12pt }) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(spacing: { line: { exact: 12pt, at_least: 10pt } }) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(tabs: { position: 1in }) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(tabs: [{ alignment: .center }]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(tabs: [{ position: 0pt }]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(tabs: [{ position: 1in }, { position: 25.4mm }]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(widow_control: yes) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(style: body) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(direction: .sideways) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(outline_level: 10) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(outline_level: .body, outline_level: .body) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "@p(line_numbering: .maybe) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(hyphenation: .always) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(snap_to_grid: maybe) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(text_alignment: .middle) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { middle: { style: .single } }) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .waving } }) [malformed]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .single, style: .double } }) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "@p(borders: {}) [empty]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { size: 0.1pt } }) [missing style]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .single, size: 0.1pt } }) [size too small]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .single, size: 13pt } }) [size too large]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .single, space: 32pt } }) [space too large]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(borders: { top: { style: .single, color: #12345 } }) [bad color]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(shading: { pattern: .clear, pattern: .solid }) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "@p(shading: { pattern: .stripes }) [malformed]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(shading: { fill: #FF0000 }) [missing pattern]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(shading: { pattern: .clear, bogus: 1 }) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid paragraph format compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure.diagnostics().len(),
            1,
            "unexpected diagnostics for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.diagnostics()[0].code(), expected_code);
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn extended_paragraph_format_emits_schema_ordered_word_properties() -> Result<(), Box<dyn Error>> {
    let source = r#"@document {
  @p(
    alignment: .distributed,
    direction: .rtl,
    outline_level: 3,
    indentation: { first_line: 12pt },
    spacing: { before: 6pt },
    keep_with_next: true,
    keep_together: false,
    widow_control: true,
    page_break_before: false,
    snap_to_grid: false,
    line_numbering: .suppress,
    hyphenation: .none,
    auto_space_latin_asian: true,
    auto_space_asian_numbers: false,
    kinsoku: true,
    overflow_punctuation: false,
    top_line_punctuation: true,
    word_wrap: false,
    adjust_right_indent: true,
    contextual_spacing: false,
    text_alignment: .center,
    borders: {
      top: { style: .single, size: 0.5pt, space: 4pt, color: #FF0000 },
      bottom: { style: .none },
      between: { style: .double, size: 6pt, space: 1pt, color: .auto }
    },
    shading: { fill: #FFFF00, color: .auto, pattern: .percent_10 },
    tabs: [{ position: 1in }]
  ) [Formatted]
}
"#;
    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains(concat!(
        "<w:pPr><w:keepNext/><w:keepLines w:val=\"0\"/>",
        "<w:pageBreakBefore w:val=\"0\"/><w:widowControl/>",
        "<w:suppressLineNumbers/><w:pBdr>",
        "<w:top w:val=\"single\" w:sz=\"4\" w:space=\"4\" w:color=\"FF0000\"/>",
        "<w:bottom w:val=\"none\"/>",
        "<w:between w:val=\"double\" w:sz=\"48\" w:space=\"1\" w:color=\"auto\"/>",
        "</w:pBdr><w:shd w:val=\"pct10\" w:color=\"auto\" w:fill=\"FFFF00\"/>",
        "<w:tabs><w:tab w:val=\"start\" w:pos=\"1440\"/></w:tabs>",
        "<w:suppressAutoHyphens/><w:kinsoku/><w:wordWrap w:val=\"0\"/>",
        "<w:overflowPunct w:val=\"0\"/><w:topLinePunct/><w:autoSpaceDE/>",
        "<w:autoSpaceDN w:val=\"0\"/><w:bidi/><w:adjustRightInd/>",
        "<w:snapToGrid w:val=\"0\"/><w:spacing w:before=\"120\"/>",
        "<w:ind w:firstLine=\"240\"/><w:contextualSpacing w:val=\"0\"/>",
        "<w:jc w:val=\"distribute\"/><w:textAlignment w:val=\"center\"/>",
        "<w:outlineLvl w:val=\"2\"/></w:pPr>",
    )));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn standard_compound_border_styles_emit_canonical_schema_valid_word_values()
-> Result<(), Box<dyn Error>> {
    const STYLES: [(&str, &str); 19] = [
        ("dot_dash", "dotDash"),
        ("dot_dot_dash", "dotDotDash"),
        ("triple", "triple"),
        ("thin_thick_small_gap", "thinThickSmallGap"),
        ("thick_thin_small_gap", "thickThinSmallGap"),
        ("thin_thick_thin_small_gap", "thinThickThinSmallGap"),
        ("thin_thick_medium_gap", "thinThickMediumGap"),
        ("thick_thin_medium_gap", "thickThinMediumGap"),
        ("thin_thick_thin_medium_gap", "thinThickThinMediumGap"),
        ("thin_thick_large_gap", "thinThickLargeGap"),
        ("thick_thin_large_gap", "thickThinLargeGap"),
        ("thin_thick_thin_large_gap", "thinThickThinLargeGap"),
        ("double_wave", "doubleWave"),
        ("dash_small_gap", "dashSmallGap"),
        ("dash_dot_stroked", "dashDotStroked"),
        ("three_d_emboss", "threeDEmboss"),
        ("three_d_engrave", "threeDEngrave"),
        ("outset", "outset"),
        ("inset", "inset"),
    ];

    let mut source = String::from("@document {\n");
    for (index, (dsl_value, _)) in STYLES.into_iter().enumerate() {
        writeln!(
            source,
            "  @p(borders: {{ top: {{ style: .{dsl_value}, size: 1pt }} }}) [border {index}]"
        )?;
    }
    source.push_str("}\n");

    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(&source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(&source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    for (_, word_value) in STYLES {
        let element = format!("<w:top w:val=\"{word_value}\" w:sz=\"8\"/>");
        assert_eq!(
            document_xml.matches(&element).count(),
            1,
            "missing or duplicate compound border value {word_value}"
        );
    }

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn paragraph_direction_and_grid_clearing_emit_explicit_false_values() -> Result<(), Box<dyn Error>>
{
    let source = r#"@document {
  @p(direction: .ltr, line_numbering: .include, hyphenation: .auto) [Cleared]
  @p(outline_level: .body, text_alignment: .auto, snap_to_grid: true) [Body]
}
"#;
    let compiled = CompiledDocx::compile(source)?;
    let xml = compiled.main_document_xml();
    assert!(xml.contains(concat!(
        "<w:pPr><w:suppressLineNumbers w:val=\"0\"/><w:suppressAutoHyphens w:val=\"0\"/>",
        "<w:bidi w:val=\"0\"/></w:pPr>",
    )));
    assert!(xml.contains(
        "<w:pPr><w:snapToGrid/><w:textAlignment w:val=\"auto\"/><w:outlineLvl w:val=\"9\"/></w:pPr>",
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn character_unit_indentation_emits_canonical_schema_valid_ind_attributes()
-> Result<(), Box<dyn Error>> {
    let source = r#"@document {
  @p(
    indentation: { start_chars: 1.5, end_chars: 2, hanging_chars: 3.25 }
  ) [Character indents]
  @p(indentation: { start_chars: 0, first_line_chars: 0.5 }) [Zero and half]
}
"#;
    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains(
        "<w:pPr><w:ind w:startChars=\"150\" w:endChars=\"200\" w:hangingChars=\"325\"/></w:pPr>",
    ));
    assert!(
        document_xml
            .contains("<w:pPr><w:ind w:startChars=\"0\" w:firstLineChars=\"50\"/></w:pPr>",)
    );

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn character_unit_indentation_emits_exact_twips_fallback_when_font_size_is_known()
-> Result<(), Box<dyn Error>> {
    let source = r#"---
style word.styles.normal: paragraph {
  font: { size: .五号 }
}

style body_cn: paragraph {
  based_on: word.styles.normal
  font: { size: .小四 }
  indentation: { start: 0pt, end: 0pt, first_line_chars: 2.0 }
}

style inherited_body: paragraph {
  based_on: word.styles.normal
  indentation: { first_line_chars: 2.0 }
}
---

@document {
  @p(style: styles.body_cn) [小四首行缩进两字符]
  @p(style: styles.inherited_body) [继承五号首行缩进两字符]
  @p(indentation: { start_chars: 1.5, end_chars: 2, hanging_chars: 1.25 }) [直接段继承五号]
  @p(style: styles.body_cn, indentation: { first_line_chars: 2.0 }) [直接段按小四]
}
"#;
    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains(
        "<w:ind w:start=\"0\" w:end=\"0\" w:firstLine=\"480\" w:firstLineChars=\"200\"/>",
    ));
    assert!(styles_xml.contains("<w:ind w:firstLine=\"420\" w:firstLineChars=\"200\"/>"));

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    // Normal (.五号 = 10.5pt = 21 half-points):
    // start 1.5 -> 315 twips, end 2.0 -> 420 twips, hanging 1.25 -> 263 twips (262.5 rounded up).
    assert!(document_xml.contains(
        "<w:ind w:start=\"315\" w:startChars=\"150\" w:end=\"420\" w:endChars=\"200\" w:hanging=\"263\" w:hangingChars=\"125\"/>",
    ));
    // Direct @p referencing body_cn (.小四 = 12pt = 24 half-points): 2.0 -> 480 twips.
    assert!(document_xml.contains("<w:ind w:firstLine=\"480\" w:firstLineChars=\"200\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn character_unit_indentation_reports_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@p(indentation: { start_chars: -1 }) [negative]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { start_chars: 1.234 }) [three decimals]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { end_chars: 21474836.48 }) [overflow]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { start: 12pt, start_chars: 1 }) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { end: 12pt, end_chars: 1 }) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { first_line: 12pt, first_line_chars: 1 }) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { hanging: 12pt, hanging_chars: 1 }) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { hanging: 12pt, first_line_chars: 1 }) [form conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { first_line: 12pt, hanging_chars: 1 }) [form conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { start_chars: 1, start_chars: 2 }) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "@p(indentation: { bogus_chars: 1 }) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid character indent compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure.diagnostics().len(),
            1,
            "unexpected diagnostics for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.diagnostics()[0].code(), expected_code);
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}
#[test]
fn paragraph_text_direction_maps_all_six_tokens_in_schema_order() -> Result<(), Box<dyn Error>> {
    let source = r#"@document {
  @p(text_direction: .horizontal) [H]
  @p(text_direction: .vertical) [V]
  @p(text_direction: .bottom_to_top) [B]
  @p(text_direction: .horizontal_rotated) [HR]
  @p(text_direction: .vertical_rotated) [VR]
  @p(text_direction: .vertical_left_to_right_rotated) [VLR]
}
"#;
    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    for (dsl, word) in [
        ("horizontal", "lrTb"),
        ("vertical", "tbRl"),
        ("bottom_to_top", "btLr"),
        ("horizontal_rotated", "lrTbV"),
        ("vertical_rotated", "tbRlV"),
        ("vertical_left_to_right_rotated", "tbLrV"),
    ] {
        assert!(document_xml.contains(&format!("<w:textDirection w:val=\"{word}\"/>")));
        let _ = dsl;
    }

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn paragraph_text_direction_sits_between_jc_and_text_alignment() -> Result<(), Box<dyn Error>> {
    let source = r#"@document {
  @p(
    alignment: .right,
    text_direction: .vertical_rotated,
    text_alignment: .center
  ) [Ordered]
}
"#;
    let compiled = CompiledDocx::compile(source)?;
    let xml = compiled.main_document_xml();
    assert!(xml.contains(concat!(
        "<w:pPr><w:jc w:val=\"right\"/>",
        "<w:textDirection w:val=\"tbRlV\"/>",
        "<w:textAlignment w:val=\"center\"/></w:pPr>",
    )));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_paragraph_text_direction_reports_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@p(text_direction: .sideways) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(text_direction: .horizontal, text_direction: .vertical) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid text_direction compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure.diagnostics().len(),
            1,
            "unexpected diagnostics for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.diagnostics()[0].code(), expected_code);
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}
