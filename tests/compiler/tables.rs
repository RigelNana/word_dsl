use super::*;
#[test]
fn fixed_table_emits_ordered_deterministic_schema_valid_word_xml() -> Result<(), Box<dyn Error>> {
    let source = r#"document {
paragraph [Before]
table(
  columns: [40mm, 2.5cm, 1in],
  header: ["区域", "金额 & <总计>", "引号: \""],
  rows: [
    ['华东', "line\nnext", "\u{1F642}"],
    ["华南", "900", "5%"],
  ],
)
paragraph [After]
}
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let before = xml.find("<w:t>Before</w:t>").expect("leading paragraph");
    let table = xml.find("<w:tbl>").expect("table");
    let after = xml.find("<w:t>After</w:t>").expect("trailing paragraph");
    assert!(before < table && table < after);
    assert!(xml.contains(
        "<w:tblPr><w:tblW w:w=\"5125\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr>"
    ));
    assert!(xml.contains(
        "<w:tblGrid><w:gridCol w:w=\"2268\"/><w:gridCol w:w=\"1417\"/><w:gridCol w:w=\"1440\"/></w:tblGrid>"
    ));
    assert_eq!(xml.matches("<w:tr>").count(), 3);
    assert_eq!(xml.matches("<w:tblHeader/>").count(), 1);
    assert_eq!(xml.matches("<w:tc>").count(), 9);
    assert_eq!(xml.matches("<w:tcPr><w:tcW ").count(), 9);
    assert_eq!(xml.matches("</w:p></w:tc>").count(), 9);
    assert!(xml.contains("<w:t>金额 &amp; &lt;总计&gt;</w:t>"));
    assert!(xml.contains("<w:t>引号: &quot;</w:t>"));
    assert!(xml.contains("<w:t>line\nnext</w:t>"));
    assert!(xml.contains("<w:t>🙂</w:t>"));

    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    drop(archive);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn invalid_fixed_tables_report_precise_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "table(columns: [], rows: [])\n",
            DiagnosticCode::EmptyTableColumns,
        ),
        (
            "table(columns: [0pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [-1pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [50%], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [auto], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [4000000000pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [1in, 1in], header: [\"only\"], rows: [])\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "table(columns: [1in, 1in], rows: [[\"only\"]])\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "table(columns: [1in], rows: [[42]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [], style: \"Grid\")\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "table(columns: [1in], rows: [], span: 2)\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        ("table(rows: [])\n", DiagnosticCode::MissingTableArgument),
        (
            "table(columns: [1in])\n",
            DiagnosticCode::MissingTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[\"\\q\"]])\n",
            DiagnosticCode::InvalidStringEscape,
        ),
        (
            "table(columns: [1in], rows: [[\"\\u{1}\"]])\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid fixed table compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code() == expected_code),
            "missing {expected_code} for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}
