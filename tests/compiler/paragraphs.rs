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
            "paragraph(alignment: distributed) [invalid]\n",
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
