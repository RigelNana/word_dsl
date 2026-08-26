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
    assert!(!xml.contains("<w:gridSpan"));
    assert!(!xml.contains("<w:vMerge"));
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
fn merged_table_normalizes_rectangles_and_emits_schema_valid_word_xml() -> Result<(), Box<dyn Error>>
{
    let source = r#"table(
  columns: [1in, 1in, 1in, 1in],
  header: [
    (content: "Head", column_span: 2),
    "H3",
    "H4",
  ],
  rows: [
    [
      (content: "A", row_span: 2, column_span: 2),
      (content: "B", column_span: 2),
    ],
    [
      (content: "C", column_span: 2),
    ],
    ["D1", "D2", "D3", "D4"],
  ],
)
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(xml.matches("<w:tr>").count(), 4);
    assert_eq!(xml.matches("<w:tblHeader/>").count(), 1);
    assert_eq!(xml.matches("<w:tc>").count(), 11);
    assert_eq!(xml.matches("<w:gridSpan w:val=\"2\"/>").count(), 5);
    assert_eq!(xml.matches("<w:vMerge w:val=\"restart\"/>").count(), 1);
    assert_eq!(xml.matches("<w:vMerge w:val=\"continue\"/>").count(), 1);
    assert_eq!(
        xml.matches("<w:tcW w:w=\"2880\" w:type=\"dxa\"/>").count(),
        5
    );
    assert!(xml.contains(
        "<w:tcPr><w:tcW w:w=\"2880\" w:type=\"dxa\"/><w:gridSpan w:val=\"2\"/><w:vMerge w:val=\"restart\"/></w:tcPr>"
    ));
    assert!(xml.contains(
        "<w:tcPr><w:tcW w:w=\"2880\" w:type=\"dxa\"/><w:gridSpan w:val=\"2\"/><w:vMerge w:val=\"continue\"/></w:tcPr>"
    ));
    for text in ["Head", "A", "B", "C", "D1", "D2", "D3", "D4"] {
        assert!(xml.contains(&format!("<w:t>{text}</w:t>")));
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
fn invalid_tables_report_precise_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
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
        (
            "table(columns: [1in], rows: [])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[(content: \"x\", row_span: 0)]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[(content: \"x\", column_span: 0)]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[(content: \"x\", content: \"y\")]])\n",
            DiagnosticCode::DuplicateTableCellField,
        ),
        (
            "table(columns: [1in], rows: [[(row_span: 1)]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[(content: \"x\", future: 1)]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in, 1in], rows: [[(content: \"x\", column_span: 3)]])\n",
            DiagnosticCode::InvalidTableSpan,
        ),
        (
            "table(columns: [1in], rows: [[(content: \"x\", row_span: 2)]])\n",
            DiagnosticCode::InvalidTableSpan,
        ),
        (
            "table(columns: [1in, 1in, 1in], rows: [[\"a\", (content: \"m\", row_span: 2), \"c\"], [(content: \"x\", column_span: 2)]])\n",
            DiagnosticCode::InvalidTableSpan,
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
