use super::*;

#[test]
fn direct_paragraph_format_emits_deterministic_schema_valid_word_properties()
-> Result<(), Box<dyn Error>> {
    let source = r#"style body: paragraph {
  keep_with_next: true
  keep_together: false
}

document {
  paragraph(
    style: styles.body,
    alignment: justified,
    indentation: (start: 24pt, end: 12pt, first_line: 18pt),
    spacing: (before: 6pt, after: 9pt, line: (multiple: 1.5)),
    keep_with_next: false,
    keep_together: true,
    widow_control: false,
    page_break_before: true,
    tabs: [
      (position: 1in),
      (position: 2in, alignment: center, leader: dot),
      (position: 3in, alignment: decimal, leader: middle_dot)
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
    let source = r#"document {
  paragraph(
    alignment: left,
    indentation: (hanging: 12pt),
    spacing: (line: (exact: 14pt)),
    tabs: [
      (position: 1in, alignment: end, leader: hyphen),
      (position: 2in, alignment: bar, leader: underscore),
      (position: 3in, alignment: clear, leader: heavy)
    ]
  ) [Exact]
  paragraph(alignment: center, spacing: (line: (at_least: 15pt))) [At least]
  paragraph(alignment: right) [Right]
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
            "paragraph(alignment: left, alignment: right) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "paragraph(border: none) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
        (
            "paragraph(alignment: middle) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (first_line: 12pt, hanging: 12pt)) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(spacing: (line: (exact: 12pt, at_least: 10pt))) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(tabs: (position: 1in)) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(tabs: [(alignment: center)]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(tabs: [(position: 0pt)]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(tabs: [(position: 1in), (position: 25.4mm)]) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(widow_control: yes) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(style: body) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(direction: sideways) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(outline_level: 10) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(outline_level: body, outline_level: body) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "paragraph(line_numbering: maybe) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(hyphenation: always) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(snap_to_grid: maybe) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(text_alignment: middle) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (middle: (style: single))) [unsupported]\n",
            DiagnosticCode::UnsupportedParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: waving))) [malformed]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: single, style: double))) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "paragraph(borders: ()) [empty]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (size: 0.1pt))) [missing style]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: single, size: 0.1pt))) [size too small]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: single, size: 13pt))) [size too large]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: single, space: 32pt))) [space too large]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(borders: (top: (style: single, color: #12345))) [bad color]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(shading: (pattern: clear, pattern: solid)) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "paragraph(shading: (pattern: stripes)) [malformed]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(shading: (fill: #FF0000)) [missing pattern]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(shading: (pattern: clear, bogus: 1)) [unsupported]\n",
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
    let source = r#"document {
  paragraph(
    alignment: distributed,
    direction: rtl,
    outline_level: 3,
    indentation: (first_line: 12pt),
    spacing: (before: 6pt),
    keep_with_next: true,
    keep_together: false,
    widow_control: true,
    page_break_before: false,
    snap_to_grid: false,
    line_numbering: suppress,
    hyphenation: none,
    auto_space_latin_asian: true,
    auto_space_asian_numbers: false,
    kinsoku: true,
    overflow_punctuation: false,
    top_line_punctuation: true,
    word_wrap: false,
    adjust_right_indent: true,
    contextual_spacing: false,
    text_alignment: center,
    borders: (
      top: (style: single, size: 0.5pt, space: 4pt, color: #FF0000),
      bottom: (style: none),
      between: (style: double, size: 6pt, space: 1pt, color: auto)
    ),
    shading: (fill: #FFFF00, color: auto, pattern: percent_10),
    tabs: [(position: 1in)]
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
fn paragraph_direction_and_grid_clearing_emit_explicit_false_values() -> Result<(), Box<dyn Error>>
{
    let source = r#"document {
  paragraph(direction: ltr, line_numbering: include, hyphenation: auto) [Cleared]
  paragraph(outline_level: body, text_alignment: auto, snap_to_grid: true) [Body]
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
    let source = r#"document {
  paragraph(
    indentation: (start_chars: 1.5, end_chars: 2, hanging_chars: 3.25)
  ) [Character indents]
  paragraph(indentation: (start_chars: 0, first_line_chars: 0.5)) [Zero and half]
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
fn character_unit_indentation_reports_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "paragraph(indentation: (start_chars: -1)) [negative]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (start_chars: 1.234)) [three decimals]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (end_chars: 21474836.48)) [overflow]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (start: 12pt, start_chars: 1)) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (end: 12pt, end_chars: 1)) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (first_line: 12pt, first_line_chars: 1)) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (hanging: 12pt, hanging_chars: 1)) [axis conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (hanging: 12pt, first_line_chars: 1)) [form conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (first_line: 12pt, hanging_chars: 1)) [form conflict]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(indentation: (start_chars: 1, start_chars: 2)) [duplicate]\n",
            DiagnosticCode::DuplicateParagraphArgument,
        ),
        (
            "paragraph(indentation: (bogus_chars: 1)) [unsupported]\n",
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
    let source = r#"document {
  paragraph(text_direction: horizontal) [H]
  paragraph(text_direction: vertical) [V]
  paragraph(text_direction: bottom_to_top) [B]
  paragraph(text_direction: horizontal_rotated) [HR]
  paragraph(text_direction: vertical_rotated) [VR]
  paragraph(text_direction: vertical_left_to_right_rotated) [VLR]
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
    let source = r#"document {
  paragraph(
    alignment: right,
    text_direction: vertical_rotated,
    text_alignment: center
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
            "paragraph(text_direction: sideways) [invalid]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "paragraph(text_direction: horizontal, text_direction: vertical) [duplicate]\n",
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
