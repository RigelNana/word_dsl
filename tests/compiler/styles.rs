use super::*;
#[test]
fn typed_theme_and_paragraph_style_emit_deterministic_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = r#"---
theme {
  primary: #1F4E79
  fonts: { major: "Aptos Display", minor: "Source Han Sans SC" }
}

style heading_1: paragraph {
  based_on: word.styles.normal
  font: { family: theme.fonts.major, size: 18pt, bold: true }
  color: theme.primary
  alignment: .center
  spacing: { before: 12pt, after: 6pt }
  keep_with_next: true
}
---

@document {
  @p(style: styles.heading_1) [Styled paragraph]
  @p [Plain paragraph]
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

    let mut source = String::from("---\n");
    for (index, (dsl_value, _)) in UNDERLINES.into_iter().enumerate() {
        writeln!(
            source,
            "style underline_{index}: paragraph {{ font: {{ underline: .{dsl_value} }} }}"
        )?;
    }
    for (index, (dsl_value, _)) in BASELINES.into_iter().enumerate() {
        writeln!(
            source,
            "style baseline_{index}: paragraph {{ font: {{ baseline: .{dsl_value} }} }}"
        )?;
    }
    for (index, (dsl_value, _)) in EMPHASIS_MARKS.into_iter().enumerate() {
        writeln!(
            source,
            "style emphasis_{index}: paragraph {{ font: {{ emphasis_mark: .{dsl_value} }} }}"
        )?;
    }
    writeln!(
        source,
        "style strike_on: paragraph {{ font: {{ strikethrough: true }} }}"
    )?;
    writeln!(
        source,
        "style strike_off: paragraph {{ font: {{ strikethrough: false }} }}"
    )?;
    source.push_str(
        "---\n\
         @document {\n\
           @p(style: styles.underline_17) [Underline]\n\
           @p(style: styles.baseline_1) [Superscript]\n\
           @p(style: styles.baseline_2) [Subscript]\n\
           @p(style: styles.strike_on) [Strikethrough]\n\
           @p(style: styles.emphasis_1) [Emphasis mark]\n\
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
        "@document {\n",
        "  @p [plain __under__ ^super^ ~sub~ ~~strike~~ **bold __nested__**]\n",
        "  @p [literal _single_ ^^pair^^ ~open]\n",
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
                "---\n",
                "theme { primary: #112233, fonts: { major: \"A\", minor: \"B\" } }\n",
                "theme { primary: #445566, fonts: { major: \"C\", minor: \"D\" } }\n",
                "---\n",
                "@p [duplicate theme]\n",
            ),
            DiagnosticCode::DuplicateTheme,
        ),
        (
            "---\ntheme { primary: #12345, fonts: { major: \"A\", minor: \"B\" } }\n---\n\
             @p [invalid color]\n",
            DiagnosticCode::InvalidThemeProperty,
        ),
        (
            "---\nstyle body: paragraph { keep_with_next: true }\n\
             style body: paragraph { keep_with_next: false }\n---\n\
             @p [duplicate style]\n",
            DiagnosticCode::DuplicateStyle,
        ),
        (
            "---\nstyle body: table { font: { size: 12pt } }\n---\n@p [unsupported]\n",
            DiagnosticCode::UnsupportedStyleKind,
        ),
        (
            "---\nstyle body: paragraph { font: { size: 0pt } }\n---\n@p [invalid size]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { underline: .blink } }\n---\n@p [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { baseline: .raised } }\n---\n@p [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { strikethrough: yes } }\n---\n@p [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { emphasis_mark: .triangle } }\n---\n@p [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { keep_with_next: true, keep_with_next: false }\n---\n\
             @p [duplicate property]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "---\nstyle code: character { bold: true, font: { bold: false } }\n---\n\
             @p [duplicate flat and font]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "@p(style: styles.missing) [unknown style]\n",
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
    let source = r#"---
theme {
  primary: #1F4E79
  fonts: { major: "Aptos Display", minor: "Source Han Sans SC" }
}

style chinese_sizes: paragraph {
  font: { size: .初号, scale: 150%, spacing: -1.5pt, position: 2pt, kerning: 1.5pt }
}
style chinese_small: paragraph { font: { size: .小五 } }
style chinese_medium: paragraph { font: { size: .六号 } }

style per_script: paragraph {
  font: { family: { ascii: "Calibri", east_asia: "SimSun", complex_script: theme.fonts.minor } }
}
style shorthand: paragraph { font: { family: "Times New Roman" } }

style effects: paragraph {
  font: { bold: false, italic: false, all_caps: true, small_caps: false, strikethrough: true,
          double_strikethrough: false, outline: true, shadow: false, emboss: true,
          imprint: false, hidden: true }
}

style measure_order: paragraph {
  color: #123456
  font: { size: 12pt, scale: 100%, spacing: 1pt, position: 1pt, kerning: 0.5pt,
          underline: .single, underline_color: .auto, highlight: .yellow }
}
style underline_rgb: paragraph {
  font: { underline: .double, underline_color: #FF0000, highlight: .dark_blue }
}
style baseline_zero: paragraph { font: { baseline: .superscript, position: 0pt } }

style explicit_false_no_conflict: paragraph {
  font: { strikethrough: true, double_strikethrough: false, emboss: true, imprint: false }
}
---

@document {
  @p(style: styles.chinese_sizes) [Chinese sizes]
  @p(style: styles.chinese_small) [Small]
  @p(style: styles.chinese_medium) [Medium]
  @p(style: styles.per_script) [Per script]
  @p(style: styles.shorthand) [Shorthand]
  @p(style: styles.effects) [Effects]
  @p(style: styles.measure_order) [Measure order]
  @p(style: styles.underline_rgb) [Underline rgb]
  @p(style: styles.baseline_zero) [Baseline zero]
  @p(style: styles.explicit_false_no_conflict) [No conflict]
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
            "---\nstyle body: paragraph { font: { size: .十号 } }\n---\n@p [invalid size name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { size: 0.5pt } }\n---\n@p [below half-point range]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { size: 1639pt } }\n---\n@p [above half-point range]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { scale: 0% } }\n---\n@p [scale zero]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { scale: 601% } }\n---\n@p [scale high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { scale: 1.5% } }\n---\n@p [scale fractional]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { scale: 50 } }\n---\n@p [scale missing percent]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { scale: -10% } }\n---\n@p [scale negative]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { spacing: 1585pt } }\n---\n@p [spacing high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { spacing: -1585pt } }\n---\n@p [spacing low]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { spacing: 2 } }\n---\n@p [spacing no unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { spacing: 1mm } }\n---\n@p [spacing wrong unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { position: 16384pt } }\n---\n@p [position overflow]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { position: 0.1pt } }\n---\n@p [position inexact]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { kerning: -1pt } }\n---\n@p [kerning negative]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { kerning: 1639pt } }\n---\n@p [kerning high]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { kerning: 1.25pt } }\n---\n@p [kerning inexact]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { kerning: 2mm } }\n---\n@p [kerning wrong unit]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { underline_color: #FF0000 } }\n---\n@p [orphan]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { underline_color: .orange } }\n---\n@p [bad color]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { family: { ascii: \"A\", ascii: \"B\" } } }\n---\n\
             @p [duplicate family field]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { family: { latin: \"A\" } } }\n---\n@p [unknown field]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { family: {} } }\n---\n@p [empty record]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { family: \"\" } }\n---\n@p [empty name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { family: \"01234567890123456789012345678901\" } }\n---\n\
             @p [long name]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { strikethrough: true, double_strikethrough: true } }\n---\n\
             @p [strike conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { emboss: true, imprint: true } }\n---\n@p [imprint conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { baseline: .superscript, position: 2pt } }\n---\n\
             @p [baseline conflict]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle body: paragraph { font: { baseline: .subscript, position: -1pt } }\n---\n\
             @p [baseline conflict]\n",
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
    let source = r#"---
style note: paragraph {
  font: { size: 12pt }
  alignment: .distributed
  direction: .ltr
  outline_level: .body
  indentation: { start: 24pt }
  spacing: { before: 6pt, after: 6pt, line: { exact: 14pt } }
  keep_with_next: true
  keep_together: true
  widow_control: false
  page_break_before: false
  snap_to_grid: true
  line_numbering: .include
  hyphenation: .auto
  auto_space_latin_asian: true
  auto_space_asian_numbers: true
  kinsoku: false
  overflow_punctuation: true
  top_line_punctuation: false
  word_wrap: true
  adjust_right_indent: false
  contextual_spacing: true
  text_alignment: .baseline
  tabs: [{ position: 1in }]
  borders: { left: { style: .dashed, size: 3pt, space: 0pt, color: #00FF00 } }
  shading: { fill: .auto, color: #000000, pattern: .percent_25 }
}
---

@document {
  @p(style: styles.note) [Styled]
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
    let source = r#"---
style code_char: character {
  family: { ascii: "Consolas", east_asia: "SimSun" }
  size: 10pt
  bold: true
  color: #C7254E
}
---

@document {
  @p [Plain @span(styles.code_char) [code text] after]
  @p [@span(style: styles.code_char) [**styled**]]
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
fn span_direct_formatting_and_optional_character_style_emit_schema_valid_run_properties()
-> Result<(), Box<dyn Error>> {
    let source = r#"---
style base: character {
  italic: true
}
---

@document {
  @p [@span(family: "Consolas", size: 11pt, bold: true, underline: .double, highlight: .yellow, color: #123456) [direct]]
  @p [@span(styles.base, font: { italic: false, all_caps: true }, color: #ABCDEF) [combined]]
  @p [**@span(bold: false) [off **on**]**]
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
        "<w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" ",
        "w:eastAsia=\"Consolas\" w:cs=\"Consolas\"/><w:b/><w:color w:val=\"123456\"/>",
        "<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:highlight w:val=\"yellow\"/>",
        "<w:u w:val=\"double\"/></w:rPr><w:t>direct</w:t>",
    )));
    assert!(document_xml.contains(concat!(
        "<w:rPr><w:rStyle w:val=\"DslCharacter1\"/><w:i w:val=\"0\"/><w:caps/>",
        "<w:color w:val=\"ABCDEF\"/></w:rPr><w:t>combined</w:t>",
    )));
    assert!(
        document_xml
            .contains("<w:rPr><w:b w:val=\"0\"/></w:rPr><w:t xml:space=\"preserve\">off </w:t>")
    );
    assert!(document_xml.contains("<w:rPr><w:b/></w:rPr><w:t>on</w:t>"));

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains("<w:name w:val=\"base\"/>"));
    assert!(styles_xml.contains("<w:i/>"));
    assert!(!styles_xml.contains("Consolas"));
    assert!(!styles_xml.contains("123456"));
    assert!(!styles_xml.contains("ABCDEF"));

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
    let source = r#"---
style a: character { font: { size: 10pt } }
style b: character { font: { size: 12pt } }
---

@document {
  @p [@span(style: styles.a) [one]@span(style: styles.a) [two]]
  @p [@span(style: styles.a) [outer @span(style: styles.b) [inner]]]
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
            "---\nstyle body: paragraph { font: { size: 12pt } }\n---\n\
             @p [@span(style: styles.body) [wrong kind]]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "---\nstyle code: character { font: { size: 10pt } }\n---\n\
             @p(style: styles.code) [paragraph cannot use character]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "@p [@span(style: styles.missing) [undefined]]\n",
            DiagnosticCode::UnknownCharacterStyle,
        ),
        (
            "---\nstyle a: character { font: { size: 10pt } }\n---\n\
             @p [@span(style: styles.a, style: styles.a) [duplicate]]\n",
            DiagnosticCode::DuplicateSpanArgument,
        ),
        (
            "@p [@span() [missing argument]]\n",
            DiagnosticCode::MissingSpanStyleArgument,
        ),
        (
            "---\nstyle a: character { font: { size: 10pt } }\n---\n\
             @p [@span(style: styles.a, align: .left) [extra argument]]\n",
            DiagnosticCode::UnsupportedSpanArgument,
        ),
        (
            "---\nstyle a: character { font: { size: 10pt } }\n---\n\
             @p [@span(style: styles.a) []]\n",
            DiagnosticCode::EmptySpan,
        ),
        (
            "@p [@span(font: { size: 10pt }, font: { bold: true }) [duplicate direct]]\n",
            DiagnosticCode::DuplicateSpanArgument,
        ),
        (
            "@p [@span(bold: true, font: { bold: false }) [flat font conflict]]\n",
            DiagnosticCode::DuplicateSpanArgument,
        ),
        (
            "@p [@span(font: { size: 0.5pt }) [invalid direct]]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle a: character { font: { size: 10pt } }\n\
             style a: character { font: { size: 12pt } }\n---\n\
             @p [@span(style: styles.a) [literal]]\n",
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
    let source = r#"---
style prose: paragraph {
  indentation: { start_chars: 2, first_line_chars: 1.5 }
}
---

@document {
  @p(style: styles.prose) [Styled]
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
    let source = r#"---
style vertical_note: paragraph {
  text_direction: .vertical
}
---

@document {
  @p(style: styles.vertical_note) [Styled]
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
