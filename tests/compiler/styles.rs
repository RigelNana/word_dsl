use super::*;
#[test]
fn typed_theme_and_paragraph_style_emit_deterministic_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = r#"theme {
  primary: #1F4E79
  fonts: (major: "Aptos Display", minor: "Source Han Sans SC")
}

style heading_1: paragraph {
  based_on: word.styles.normal
  font: (family: theme.fonts.major, size: 18pt, bold: true)
  color: theme.primary
  alignment: center
  spacing: (before: 12pt, after: 6pt)
  keep_with_next: true
}

document {
  paragraph(style: styles.heading_1) [Styled paragraph]
  paragraph [Plain paragraph]
}
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/theme/theme1.xml",
            "word/styles.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:pStyle w:val=\"DslParagraph1\"/>"));
    assert_eq!(
        document_xml
            .matches("<w:pStyle w:val=\"DslParagraph1\"/>")
            .count(),
        1
    );

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains(
        "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"DslParagraph1\">"
    ));
    assert!(styles_xml.contains("<w:name w:val=\"heading_1\"/>"));
    assert!(styles_xml.contains(
        "<w:rFonts w:asciiTheme=\"majorHAnsi\" w:hAnsiTheme=\"majorHAnsi\" \
         w:eastAsiaTheme=\"majorEastAsia\" w:cstheme=\"majorBidi\"/>"
    ));
    assert!(styles_xml.contains("<w:spacing w:before=\"240\" w:after=\"120\"/>"));
    assert!(styles_xml.contains("<w:jc w:val=\"center\"/>"));
    assert!(styles_xml.contains("<w:color w:val=\"auto\" w:themeColor=\"accent1\"/>"));
    assert!(styles_xml.contains("<w:sz w:val=\"36\"/><w:szCs w:val=\"36\"/>"));

    let theme_xml = zip_entry_text(&first_bytes, "word/theme/theme1.xml")?;
    assert!(theme_xml.contains("<a:accent1><a:srgbClr val=\"1F4E79\"/></a:accent1>"));
    assert!(theme_xml.contains("<a:majorFont><a:latin typeface=\"Aptos Display\"/>"));
    assert!(theme_xml.contains("<a:minorFont><a:latin typeface=\"Source Han Sans SC\"/>"));

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\""
    ));
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\""
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn character_style_extensions_emit_deterministic_schema_valid_word_values()
-> Result<(), Box<dyn Error>> {
    const UNDERLINES: [(&str, &str); 18] = [
        ("none", "none"),
        ("single", "single"),
        ("words", "words"),
        ("double", "double"),
        ("thick", "thick"),
        ("dotted", "dotted"),
        ("dotted_heavy", "dottedHeavy"),
        ("dash", "dash"),
        ("dashed_heavy", "dashedHeavy"),
        ("dash_long", "dashLong"),
        ("dash_long_heavy", "dashLongHeavy"),
        ("dot_dash", "dotDash"),
        ("dash_dot_heavy", "dashDotHeavy"),
        ("dot_dot_dash", "dotDotDash"),
        ("dash_dot_dot_heavy", "dashDotDotHeavy"),
        ("wave", "wave"),
        ("wavy_heavy", "wavyHeavy"),
        ("wavy_double", "wavyDouble"),
    ];
    const BASELINES: [(&str, &str); 3] = [
        ("normal", "baseline"),
        ("superscript", "superscript"),
        ("subscript", "subscript"),
    ];
    const EMPHASIS_MARKS: [(&str, &str); 5] = [
        ("none", "none"),
        ("dot", "dot"),
        ("comma", "comma"),
        ("circle", "circle"),
        ("under_dot", "underDot"),
    ];

    let mut source = String::new();
    for (index, (dsl_value, _)) in UNDERLINES.into_iter().enumerate() {
        writeln!(
            source,
            "style underline_{index}: paragraph {{ font: (underline: {dsl_value}) }}"
        )?;
    }
    for (index, (dsl_value, _)) in BASELINES.into_iter().enumerate() {
        writeln!(
            source,
            "style baseline_{index}: paragraph {{ font: (baseline: {dsl_value}) }}"
        )?;
    }
    for (index, (dsl_value, _)) in EMPHASIS_MARKS.into_iter().enumerate() {
        writeln!(
            source,
            "style emphasis_{index}: paragraph {{ font: (emphasis_mark: {dsl_value}) }}"
        )?;
    }
    writeln!(
        source,
        "style strike_on: paragraph {{ font: (strikethrough: true) }}"
    )?;
    writeln!(
        source,
        "style strike_off: paragraph {{ font: (strikethrough: false) }}"
    )?;
    source.push_str(
        "document {\n\
           paragraph(style: styles.underline_17) [Underline]\n\
           paragraph(style: styles.baseline_1) [Superscript]\n\
           paragraph(style: styles.baseline_2) [Subscript]\n\
           paragraph(style: styles.strike_on) [Strikethrough]\n\
           paragraph(style: styles.emphasis_1) [Emphasis mark]\n\
         }\n",
    );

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

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    for (_, word_value) in UNDERLINES {
        let element = format!("<w:u w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate underline value {word_value}"
        );
    }
    for (_, word_value) in BASELINES {
        let element = format!("<w:vertAlign w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate baseline value {word_value}"
        );
    }
    for (_, word_value) in EMPHASIS_MARKS {
        let element = format!("<w:em w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate emphasis-mark value {word_value}"
        );
    }
    assert_eq!(styles_xml.matches("<w:strike/>").count(), 1);
    assert_eq!(styles_xml.matches("<w:strike w:val=\"0\"/>").count(), 1);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn inline_formatting_sugar_emits_deterministic_schema_valid_run_properties()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "document {\n",
        "  paragraph [plain __under__ ^super^ ~sub~ ~~strike~~ **bold __nested__**]\n",
        "  paragraph [literal _single_ ^^pair^^ ~open]\n",
        "}\n",
    );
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
    assert_eq!(document_xml.matches("<w:u w:val=\"single\"/>").count(), 2);
    assert_eq!(
        document_xml
            .matches("<w:vertAlign w:val=\"superscript\"/>")
            .count(),
        1
    );
    assert_eq!(
        document_xml
            .matches("<w:vertAlign w:val=\"subscript\"/>")
            .count(),
        1
    );
    assert_eq!(document_xml.matches("<w:strike/>").count(), 1);
    assert!(document_xml.contains("<w:rPr><w:u w:val=\"single\"/></w:rPr><w:t>under</w:t>"));
    assert!(
        document_xml
            .contains("<w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>super</w:t>")
    );
    assert!(
        document_xml.contains("<w:rPr><w:vertAlign w:val=\"subscript\"/></w:rPr><w:t>sub</w:t>")
    );
    assert!(document_xml.contains("<w:rPr><w:strike/></w:rPr><w:t>strike</w:t>"));
    assert!(document_xml.contains("<w:rPr><w:b/><w:u w:val=\"single\"/></w:rPr><w:t>nested</w:t>"));
    assert!(document_xml.contains("<w:t>literal _single_ ^^pair^^ ~open</w:t>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn invalid_theme_and_style_declarations_report_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            concat!(
                "theme { primary: #112233, fonts: (major: \"A\", minor: \"B\") }\n",
                "theme { primary: #445566, fonts: (major: \"C\", minor: \"D\") }\n",
                "paragraph [duplicate theme]\n",
            ),
            DiagnosticCode::DuplicateTheme,
        ),
        (
            "theme { primary: #12345, fonts: (major: \"A\", minor: \"B\") }\n\
             paragraph [invalid color]\n",
            DiagnosticCode::InvalidThemeProperty,
        ),
        (
            "style body: paragraph { keep_with_next: true }\n\
             style body: paragraph { keep_with_next: false }\n\
             paragraph [duplicate style]\n",
            DiagnosticCode::DuplicateStyle,
        ),
        (
            "style body: character { font: (size: 12pt) }\nparagraph [unsupported]\n",
            DiagnosticCode::UnsupportedStyleKind,
        ),
        (
            "style body: paragraph { font: (size: 0pt) }\nparagraph [invalid size]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (underline: blink) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (baseline: raised) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (strikethrough: yes) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (emphasis_mark: triangle) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { keep_with_next: true, keep_with_next: false }\n\
             paragraph [duplicate property]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "paragraph(style: styles.missing) [unknown style]\n",
            DiagnosticCode::UnknownStyle,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid theme or style source compiled successfully: {source:?}"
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
