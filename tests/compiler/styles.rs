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
            "style body: table { font: (size: 12pt) }\nparagraph [unsupported]\n",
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
#[test]
fn full_character_formatting_emits_deterministic_schema_valid_run_properties()
-> Result<(), Box<dyn Error>> {
    let source = r#"theme {
  primary: #1F4E79
  fonts: (major: "Aptos Display", minor: "Source Han Sans SC")
}

style chinese_sizes: paragraph {
  font: (size: 初号, scale: 150%, spacing: -1.5pt, position: 2pt, kerning: 1.5pt)
}
style chinese_small: paragraph { font: (size: 小五) }
style chinese_medium: paragraph { font: (size: 六号) }

style per_script: paragraph {
  font: (family: (ascii: "Calibri", east_asia: "SimSun", complex_script: theme.fonts.minor))
}
style shorthand: paragraph { font: (family: "Times New Roman") }

style effects: paragraph {
  font: (bold: false, italic: false, all_caps: true, small_caps: false, strikethrough: true,
         double_strikethrough: false, outline: true, shadow: false, emboss: true,
         imprint: false, hidden: true)
}

style measure_order: paragraph {
  color: #123456
  font: (size: 12pt, scale: 100%, spacing: 1pt, position: 1pt, kerning: 0.5pt,
         underline: single, underline_color: auto, highlight: yellow)
}
style underline_rgb: paragraph {
  font: (underline: double, underline_color: #FF0000, highlight: dark_blue)
}
style baseline_zero: paragraph { font: (baseline: superscript, position: 0pt) }

style explicit_false_no_conflict: paragraph {
  font: (strikethrough: true, double_strikethrough: false, emboss: true, imprint: false)
}

document {
  paragraph(style: styles.chinese_sizes) [Chinese sizes]
  paragraph(style: styles.chinese_small) [Small]
  paragraph(style: styles.chinese_medium) [Medium]
  paragraph(style: styles.per_script) [Per script]
  paragraph(style: styles.shorthand) [Shorthand]
  paragraph(style: styles.effects) [Effects]
  paragraph(style: styles.measure_order) [Measure order]
  paragraph(style: styles.underline_rgb) [Underline rgb]
  paragraph(style: styles.baseline_zero) [Baseline zero]
  paragraph(style: styles.explicit_false_no_conflict) [No conflict]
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

    assert!(
        styles_xml.contains("<w:spacing w:val=\"-30\"/><w:w w:val=\"150\"/><w:kern w:val=\"3\"/>")
    );
    assert!(
        styles_xml.contains("<w:position w:val=\"4\"/><w:sz w:val=\"84\"/><w:szCs w:val=\"84\"/>")
    );
    assert!(styles_xml.contains("<w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"));
    assert!(styles_xml.contains("<w:sz w:val=\"15\"/><w:szCs w:val=\"15\"/>"));

    assert!(
        styles_xml.contains(
            "<w:rFonts w:ascii=\"Calibri\" w:eastAsia=\"SimSun\" w:cstheme=\"minorBidi\"/>"
        )
    );
    assert_eq!(
        styles_xml
            .matches(
                "<w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" \
                       w:eastAsia=\"Times New Roman\" w:cs=\"Times New Roman\"/>"
            )
            .count(),
        1
    );
    assert_eq!(
        styles_xml
            .matches(
                "<w:rFonts w:ascii=\"Calibri\" w:eastAsia=\"SimSun\" w:cstheme=\"minorBidi\"/>"
            )
            .count(),
        1
    );
    assert!(!styles_xml.contains("w:hAnsi=\"Calibri\""));

    assert!(styles_xml.contains(
        "<w:rPr><w:b w:val=\"0\"/><w:i w:val=\"0\"/><w:caps/><w:smallCaps w:val=\"0\"/>"
    ));
    assert!(styles_xml.contains(
        "<w:strike/><w:dstrike w:val=\"0\"/><w:outline/><w:shadow w:val=\"0\"/><w:emboss/>"
    ));
    assert!(styles_xml.contains("<w:imprint w:val=\"0\"/><w:vanish/></w:rPr>"));

    assert!(
        styles_xml
            .contains("<w:color w:val=\"123456\"/><w:spacing w:val=\"20\"/><w:w w:val=\"100\"/>")
    );
    assert!(styles_xml.contains(
        "<w:kern w:val=\"1\"/><w:position w:val=\"2\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>"
    ));
    assert!(
        styles_xml
            .contains("<w:highlight w:val=\"yellow\"/><w:u w:val=\"single\" w:color=\"auto\"/>")
    );
    assert!(styles_xml.contains("<w:u w:val=\"double\" w:color=\"FF0000\"/>"));
    assert!(styles_xml.contains("<w:highlight w:val=\"darkBlue\"/>"));
    assert!(styles_xml.contains("<w:position w:val=\"0\"/><w:vertAlign w:val=\"superscript\"/>"));
    assert_eq!(styles_xml.matches("<w:strike/>").count(), 2);
    assert_eq!(styles_xml.matches("<w:dstrike w:val=\"0\"/>").count(), 2);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:pStyle w:val=\"DslParagraph10\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn invalid_character_formatting_values_report_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "style body: paragraph { font: (size: 十号) }\nparagraph [invalid size name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (size: 0.5pt) }\nparagraph [below half-point range]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (size: 1639pt) }\nparagraph [above half-point range]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (scale: 0%) }\nparagraph [scale zero]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (scale: 601%) }\nparagraph [scale high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (scale: 1.5%) }\nparagraph [scale fractional]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (scale: 50) }\nparagraph [scale missing percent]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (scale: -10%) }\nparagraph [scale negative]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (spacing: 1585pt) }\nparagraph [spacing high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (spacing: -1585pt) }\nparagraph [spacing low]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (spacing: 2) }\nparagraph [spacing no unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (spacing: 1mm) }\nparagraph [spacing wrong unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (position: 16384pt) }\nparagraph [position overflow]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (position: 0.1pt) }\nparagraph [position inexact]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (kerning: -1pt) }\nparagraph [kerning negative]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (kerning: 1639pt) }\nparagraph [kerning high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (kerning: 1.25pt) }\nparagraph [kerning inexact]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (kerning: 2mm) }\nparagraph [kerning wrong unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (underline_color: #FF0000) }\nparagraph [orphan]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (underline_color: orange) }\nparagraph [bad color]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (family: (ascii: \"A\", ascii: \"B\")) }\n\
             paragraph [duplicate family field]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "style body: paragraph { font: (family: (latin: \"A\")) }\nparagraph [unknown field]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (family: ()) }\nparagraph [empty record]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (family: \"\") }\nparagraph [empty name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (family: \"01234567890123456789012345678901\") }\n\
             paragraph [long name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (strikethrough: true, double_strikethrough: true) }\n\
             paragraph [strike conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (emboss: true, imprint: true) }\nparagraph [imprint conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (baseline: superscript, position: 2pt) }\n\
             paragraph [baseline conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (baseline: subscript, position: -1pt) }\n\
             paragraph [baseline conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid character formatting source compiled successfully: {source:?}"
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
fn paragraph_style_carries_full_paragraph_format_in_schema_order() -> Result<(), Box<dyn Error>> {
    let source = r#"style note: paragraph {
  font: (size: 12pt)
  alignment: distributed
  direction: ltr
  outline_level: body
  indentation: (start: 24pt)
  spacing: (before: 6pt, after: 6pt, line: (exact: 14pt))
  keep_with_next: true
  keep_together: true
  widow_control: false
  page_break_before: false
  snap_to_grid: true
  line_numbering: include
  hyphenation: auto
  auto_space_latin_asian: true
  auto_space_asian_numbers: true
  kinsoku: false
  overflow_punctuation: true
  top_line_punctuation: false
  word_wrap: true
  adjust_right_indent: false
  contextual_spacing: true
  text_alignment: baseline
  tabs: [(position: 1in)]
  borders: (left: (style: dashed, size: 3pt, space: 0pt, color: #00FF00))
  shading: (fill: auto, color: #000000, pattern: percent_25)
}

document {
  paragraph(style: styles.note) [Styled]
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
    assert!(styles_xml.contains(concat!(
        "<w:pPr><w:keepNext/><w:keepLines/><w:pageBreakBefore w:val=\"0\"/>",
        "<w:widowControl w:val=\"0\"/><w:suppressLineNumbers w:val=\"0\"/>",
        "<w:pBdr><w:left w:val=\"dashed\" w:sz=\"24\" w:space=\"0\" w:color=\"00FF00\"/></w:pBdr>",
        "<w:shd w:val=\"pct25\" w:color=\"000000\" w:fill=\"auto\"/>",
        "<w:tabs><w:tab w:val=\"start\" w:pos=\"1440\"/></w:tabs>",
        "<w:suppressAutoHyphens w:val=\"0\"/><w:kinsoku w:val=\"0\"/><w:wordWrap/>",
        "<w:overflowPunct/><w:topLinePunct w:val=\"0\"/><w:autoSpaceDE/><w:autoSpaceDN/>",
        "<w:bidi w:val=\"0\"/><w:adjustRightInd w:val=\"0\"/><w:snapToGrid/>",
        "<w:spacing w:before=\"120\" w:after=\"120\" w:line=\"280\" w:lineRule=\"exact\"/>",
        "<w:ind w:start=\"480\"/><w:contextualSpacing/><w:jc w:val=\"distribute\"/>",
        "<w:textAlignment w:val=\"baseline\"/><w:outlineLvl w:val=\"9\"/></w:pPr>",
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
fn character_style_and_span_emit_deterministic_schema_valid_parts() -> Result<(), Box<dyn Error>> {
    let source = r#"style code_char: character {
  font: (family: (ascii: "Consolas", east_asia: "SimSun"), size: 10pt, bold: true)
  color: #C7254E
}

document {
  paragraph [Plain span(style: styles.code_char) [code text] after]
  paragraph [span(style: styles.code_char) [**styled**]]
}
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(
        document_xml
            .contains("<w:rPr><w:rStyle w:val=\"DslCharacter1\"/></w:rPr><w:t>code text</w:t>")
    );
    assert!(
        document_xml
            .contains("<w:rPr><w:rStyle w:val=\"DslCharacter1\"/><w:b/></w:rPr><w:t>styled</w:t>")
    );
    assert!(document_xml.contains("<w:t xml:space=\"preserve\">Plain </w:t>"));
    assert!(document_xml.contains("<w:t xml:space=\"preserve\"> after</w:t>"));

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains(
        "<w:style w:type=\"character\" w:default=\"1\" w:styleId=\"DefaultParagraphFont\">"
    ));
    assert!(styles_xml.contains("<w:name w:val=\"Default Paragraph Font\"/>"));
    assert!(styles_xml.contains(
        "<w:style w:type=\"character\" w:customStyle=\"1\" w:styleId=\"DslCharacter1\">"
    ));
    assert!(styles_xml.contains("<w:name w:val=\"code_char\"/>"));
    assert!(styles_xml.contains("<w:basedOn w:val=\"DefaultParagraphFont\"/>"));
    assert!(styles_xml.contains("<w:rFonts w:ascii=\"Consolas\" w:eastAsia=\"SimSun\"/>"));
    assert!(styles_xml.contains("<w:b/>"));
    assert!(styles_xml.contains("<w:color w:val=\"C7254E\"/>"));
    assert!(styles_xml.contains("<w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn adjacent_spans_form_run_merge_barriers_and_nested_spans_override() -> Result<(), Box<dyn Error>>
{
    let source = r#"style a: character { font: (size: 10pt) }
style b: character { font: (size: 12pt) }

document {
  paragraph [span(style: styles.a) [one]span(style: styles.a) [two]]
  paragraph [span(style: styles.a) [outer span(style: styles.b) [inner]]]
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
    // Same-style adjacent spans must stay separate runs (merge barrier).
    assert_eq!(
        document_xml
            .matches("<w:rPr><w:rStyle w:val=\"DslCharacter1\"/></w:rPr><w:t>one</w:t>")
            .count(),
        1
    );
    assert_eq!(
        document_xml
            .matches("<w:rPr><w:rStyle w:val=\"DslCharacter1\"/></w:rPr><w:t>two</w:t>")
            .count(),
        1
    );
    // The innermost explicit character style wins for nested spans.
    assert!(document_xml.contains(
        "<w:rPr><w:rStyle w:val=\"DslCharacter1\"/></w:rPr><w:t xml:space=\"preserve\">outer </w:t>"
    ));
    assert!(
        document_xml.contains("<w:rPr><w:rStyle w:val=\"DslCharacter2\"/></w:rPr><w:t>inner</w:t>")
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
fn invalid_span_usages_report_stable_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "style body: paragraph { font: (size: 12pt) }\n\
             paragraph [span(style: styles.body) [wrong kind]]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "style code: character { font: (size: 10pt) }\n\
             paragraph(style: styles.code) [paragraph cannot use character]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "paragraph [span(style: styles.missing) [undefined]]\n",
            DiagnosticCode::UnknownCharacterStyle,
        ),
        (
            "style a: character { font: (size: 10pt) }\n\
             paragraph [span(style: styles.a, style: styles.a) [duplicate]]\n",
            DiagnosticCode::DuplicateSpanArgument,
        ),
        (
            "paragraph [span() [missing argument]]\n",
            DiagnosticCode::MissingSpanStyleArgument,
        ),
        (
            "style a: character { font: (size: 10pt) }\n\
             paragraph [span(style: styles.a, align: left) [extra argument]]\n",
            DiagnosticCode::UnsupportedSpanArgument,
        ),
        (
            "style a: character { font: (size: 10pt) }\n\
             paragraph [span(style: styles.a) []]\n",
            DiagnosticCode::EmptySpan,
        ),
        (
            "style a: character { font: (size: 10pt) }\n\
             style a: character { font: (size: 12pt) }\n\
             paragraph [span(style: styles.a) [literal]]\n",
            DiagnosticCode::DuplicateStyle,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid span source compiled successfully: {source:?}"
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
fn paragraph_style_reuses_character_unit_indentation() -> Result<(), Box<dyn Error>> {
    let source = r#"style prose: paragraph {
  indentation: (start_chars: 2, first_line_chars: 1.5)
}

document {
  paragraph(style: styles.prose) [Styled]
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
    assert!(
        styles_xml
            .contains("<w:pPr><w:ind w:startChars=\"200\" w:firstLineChars=\"150\"/></w:pPr>",)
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
fn paragraph_style_reuses_text_direction() -> Result<(), Box<dyn Error>> {
    let source = r#"style vertical_note: paragraph {
  text_direction: vertical
}

document {
  paragraph(style: styles.vertical_note) [Styled]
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
    assert!(styles_xml.contains("<w:pPr><w:textDirection w:val=\"tbRl\"/></w:pPr>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
