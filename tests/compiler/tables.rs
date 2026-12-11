use super::*;
#[test]
fn fixed_table_emits_ordered_deterministic_schema_valid_word_xml() -> Result<(), Box<dyn Error>> {
    let source = r#"@document {
@p [Before]
@table(columns: [40mm, 2.5cm, 1in]) {
  @thead {
    @cell [区域]
    @cell [金额 & <总计>]
    @cell [引号: "]
  }
  @row {
    @cell [@{'华东'}]
    @cell [@{"line\nnext"}]
    @cell [@{"\u{1F642}"}]
  }
  @row {
    @cell [华南]
    @cell [900]
    @cell [5%]
  }
}
@p [After]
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
    let source = r#"@table(columns: [1in, 1in, 1in, 1in]) {
  @thead {
    @cell(column_span: 2) [Head]
    @cell [H3]
    @cell [H4]
  }
  @row {
    @cell(row_span: 2, column_span: 2) [A]
    @cell(column_span: 2) [B]
  }
  @row {
    @cell(column_span: 2) [C]
  }
  @row {
    @cell [D1]
    @cell [D2]
    @cell [D3]
    @cell [D4]
  }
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
fn complex_table_widths_emit_typed_layouts_and_merge_plans() -> Result<(), Box<dyn Error>> {
    let source = r#"@document {
@table(layout: .autofit, width: 100%, columns: [.auto, 1in, 25%]) {
  @row {
    @cell(column_span: 2) [Mixed]
    @cell [Percent]
  }
  @row {
    @cell [Auto]
    @cell [Absolute]
    @cell [Quarter]
  }
}
@table(layout: .fixed, width: .auto, columns: [25%, 25%, 50%]) {
  @row {
    @cell(row_span: 2, column_span: 2) [Half]
    @cell [Top]
  }
  @row {
    @cell [Bottom]
  }
}
@table(columns: [.auto, .auto]) {
  @row {
    @cell [Left]
    @cell [Right]
  }
}
@table(layout: .autofit, width: 6in, columns: [.auto]) {
  @row {
    @cell [Absolute table width]
  }
}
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

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(xml.matches("<w:tbl>").count(), 4);
    assert!(xml.contains(
        "<w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblLayout w:type=\"autofit\"/></w:tblPr>"
    ));
    assert!(
        xml.contains("<w:tblGrid><w:gridCol/><w:gridCol w:w=\"1440\"/><w:gridCol/></w:tblGrid>")
    );
    assert!(xml.contains("<w:tcPr><w:gridSpan w:val=\"2\"/></w:tcPr><w:p><w:r><w:t>Mixed</w:t>"));
    assert_eq!(
        xml.matches("<w:tcW w:w=\"1250\" w:type=\"pct\"/>").count(),
        2
    );
    assert!(xml.contains("<w:tcW w:w=\"0\" w:type=\"auto\"/>"));
    assert!(xml.contains("<w:tcW w:w=\"1440\" w:type=\"dxa\"/>"));

    assert!(xml.contains(
        "<w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol/><w:gridCol/><w:gridCol/></w:tblGrid>"
    ));
    assert_eq!(
        xml.matches("<w:tcW w:w=\"2500\" w:type=\"pct\"/>").count(),
        4
    );
    assert!(xml.contains(
        "<w:tcW w:w=\"2500\" w:type=\"pct\"/><w:gridSpan w:val=\"2\"/><w:vMerge w:val=\"restart\"/>"
    ));
    assert!(xml.contains(
        "<w:tcW w:w=\"2500\" w:type=\"pct\"/><w:gridSpan w:val=\"2\"/><w:vMerge w:val=\"continue\"/>"
    ));
    assert_eq!(
        xml.matches(
            "<w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblLayout w:type=\"autofit\"/></w:tblPr><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>"
        )
        .count(),
        1
    );
    assert!(xml.contains(
        "<w:tblPr><w:tblW w:w=\"8640\" w:type=\"dxa\"/><w:tblLayout w:type=\"autofit\"/></w:tblPr><w:tblGrid><w:gridCol/></w:tblGrid>"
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
fn invalid_tables_report_precise_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@table(columns: []) {}\n",
            DiagnosticCode::EmptyTableColumns,
        ),
        (
            "@table(columns: [0pt]) {}\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [-1pt]) {}\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [4000000000pt]) {}\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [1in, 1in]) { @thead { @cell [only] } }\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "@table(columns: [1in, 1in]) { @row { @cell [only] } }\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "@table(columns: [1in], style: \"Grid\") { @row { @cell [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table(columns: [1in], span: 2) { @row { @cell [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table(columns: [1in], rows: []) { @row { @cell [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table(columns: [1in], header: []) { @row { @cell [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table() { @row { @cell [x] } }\n",
            DiagnosticCode::MissingTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell [@{\"\\q\"}] } }\n",
            DiagnosticCode::InvalidStringEscape,
        ),
        (
            "@table(columns: [1in]) { @row { @cell [@{\"\\u{1}\"}] } }\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
        (
            "@table(columns: [1in]) {}\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(row_span: 0) [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(column_span: 0) [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(row_span: 1, row_span: 2) [x] } }\n",
            DiagnosticCode::DuplicateTableCellField,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(future: 1) [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in, 1in]) { @row { @cell(column_span: 3) [x] } }\n",
            DiagnosticCode::InvalidTableSpan,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(row_span: 2) [x] } }\n",
            DiagnosticCode::InvalidTableSpan,
        ),
        (
            concat!(
                "@table(columns: [1in, 1in, 1in]) {\n",
                "  @row { @cell [a] @cell(row_span: 2) [m] @cell [c] }\n",
                "  @row { @cell(column_span: 2) [x] }\n",
                "}\n",
            ),
            DiagnosticCode::InvalidTableSpan,
        ),
        (
            "@table(layout: .future, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(layout: .fixed, layout: .autofit, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::DuplicateTableArgument,
        ),
        (
            "@table(width: .auto, width: 100%, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::DuplicateTableArgument,
        ),
        (
            "@table(layout: .fixed, columns: [.auto]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [0%]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [-1%]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [0.001%]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [100.01%]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(columns: [.future]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(width: -1%, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(width: 100.01%, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "@table(width: { kind: .auto }, columns: [1in]) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid table compiled successfully: {source:?}"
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

#[derive(Clone, Copy)]
struct NoTableAssets;

impl AssetStore for NoTableAssets {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("asset not found")
    }
}

fn compile_table_with_inputs(
    source: &str,
    inputs: &InputValues,
) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(Compiler::new()
        .build_with_inputs(source, inputs, &NoTableAssets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner())
}

#[test]
fn dynamic_table_rows_cells_rich_content_and_controls_are_deterministic_and_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "enum Visibility { show, hide }\n",
        "params {\n",
        "  rows: list<{ name: string, quantity: int }>,\n",
        "  visibility: Visibility\n",
        "}\n",
        "component label(value: string) -> inline [**@value**]\n",
        "---\n",
        "@table(layout: .fixed, columns: [2in, 1in]) {\n",
        "  @thead(sdt: { kind: .rich_text, temporary: true }) {\n",
        "    @cell [Name]\n",
        "    @match params.visibility {\n",
        "      .show => { @cell [Quantity] }\n",
        "      _ => { @cell [Hidden] }\n",
        "    }\n",
        "  }\n",
        "  @for item in params.rows {\n",
        "    @row(sdt: { kind: .rich_text, temporary: item.quantity > 0 }) {\n",
        "      @cell(sdt: { kind: .rich_text, temporary: item.quantity > 2 }) {\n",
        "        @p [@label(item.name)]\n",
        "        @p [summary]\n",
        "        @p [Page @word.page()]\n",
        "        @list(.unordered) { @item [detail] }\n",
        "      }\n",
        "      @if item.quantity > 0 {\n",
        "        @cell [@item.quantity]\n",
        "      } @else {\n",
        "        @cell [zero]\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(
        r#"{"rows":[{"name":"Alpha","quantity":2},{"name":"Beta","quantity":3}],"visibility":"show"}"#,
    )?;
    let first = compile_table_with_inputs(source, &inputs)?;
    let second = compile_table_with_inputs(source, &inputs)?;
    assert_eq!(first, second);

    let xml = zip_entry_text(&first, "word/document.xml")?;
    assert_eq!(xml.matches("<w:tbl>").count(), 1);
    assert_eq!(xml.matches("<w:tr>").count(), 3);
    assert_eq!(xml.matches("<w:tc>").count(), 6);
    assert_eq!(xml.matches("<w:tblHeader/>").count(), 1);
    assert_eq!(xml.matches("<w:numPr>").count(), 2);
    assert_eq!(xml.matches("<w:temporary/>").count(), 4);
    for text in [
        "Name", "Quantity", "Alpha", "Beta", "summary", "detail", "2", "3",
    ] {
        assert!(xml.contains(&format!("<w:t>{text}</w:t>")), "{text}");
    }
    assert!(!xml.contains("<w:t>Hidden</w:t>"));
    assert!(!xml.contains("<w:t>zero</w:t>"));
    assert_eq!(xml.matches("<w:b/>").count(), 2);
    assert_eq!(
        xml.matches("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\"></w:fldSimple>")
            .count(),
        2
    );
    let settings = zip_entry_text(&first, "word/settings.xml")?;
    assert!(settings.contains("<w:updateFields w:val=\"true\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn table_row_and_cell_direct_formatting_is_deterministic_and_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = r#"@table(
  layout: .fixed,
  width: 4in,
  columns: [2in, 2in],
  alignment: .center,
  indent: 12pt,
  direction: .rtl,
  cell_spacing: 2pt,
  cell_margins: { top: 1pt, left: 2pt, bottom: 3pt, right: 4pt },
  borders: {
    top: { style: .single, size: 0.5pt, space: 1pt, color: #112233 },
    inside_horizontal: { style: .thin_thick_small_gap, size: 1pt, color: .auto },
    inside_vertical: { style: .dotted }
  },
  shading: { fill: #DDEEFF, color: .auto, pattern: .percent_10 }
) {
  @thead(height: { value: 20pt, rule: .exact }, allow_split: false) {
    @cell(
      margins: { top: 5pt, left: 6pt, bottom: 7pt, right: 8pt },
      borders: {
        top: { style: .thick_thin_large_gap, size: 1pt, color: #AABBCC },
        diagonal_down: { style: .single },
        diagonal_up: { style: .dashed }
      },
      shading: { fill: #ABCDEF, pattern: .clear },
      vertical_alignment: .center,
      text_direction: .vertical,
      wrap: false,
      fit_text: true
    ) [Header A]
    @cell [Header B]
  }
  @row(height: 10pt, allow_split: true) {
    @cell(
      vertical_alignment: .bottom,
      text_direction: .horizontal_rotated,
      wrap: true,
      fit_text: false
    ) [Body A]
    @cell [Body B]
  }
}
"#;
    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let second = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, second);

    let xml = zip_entry_text(&first, "word/document.xml")?;
    assert!(xml.contains(concat!(
        "<w:tblPr><w:bidiVisual/><w:tblW w:w=\"5760\" w:type=\"dxa\"/>",
        "<w:jc w:val=\"center\"/><w:tblCellSpacing w:w=\"40\" w:type=\"dxa\"/>",
        "<w:tblInd w:w=\"240\" w:type=\"dxa\"/><w:tblBorders>",
        "<w:top w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"112233\"/>",
        "<w:insideH w:val=\"thinThickSmallGap\" w:sz=\"8\" w:color=\"auto\"/>",
        "<w:insideV w:val=\"dotted\"/></w:tblBorders>",
        "<w:shd w:val=\"pct10\" w:color=\"auto\" w:fill=\"DDEEFF\"/>",
        "<w:tblLayout w:type=\"fixed\"/><w:tblCellMar>",
        "<w:top w:w=\"20\" w:type=\"dxa\"/><w:left w:w=\"40\" w:type=\"dxa\"/>",
        "<w:bottom w:w=\"60\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/>",
        "</w:tblCellMar></w:tblPr>"
    )));
    assert!(xml.contains(concat!(
        "<w:trPr><w:trHeight w:val=\"400\" w:hRule=\"exact\"/>",
        "<w:cantSplit/><w:tblHeader/></w:trPr>"
    )));
    assert!(xml.contains(concat!(
        "<w:trPr><w:trHeight w:val=\"200\" w:hRule=\"atLeast\"/>",
        "<w:cantSplit w:val=\"0\"/></w:trPr>"
    )));
    assert!(xml.contains(concat!(
        "<w:tcPr><w:tcW w:w=\"2880\" w:type=\"dxa\"/><w:tcBorders>",
        "<w:top w:val=\"thickThinLargeGap\" w:sz=\"8\" w:color=\"AABBCC\"/>",
        "<w:tl2br w:val=\"single\"/><w:tr2bl w:val=\"dashed\"/>",
        "</w:tcBorders><w:shd w:val=\"clear\" w:fill=\"ABCDEF\"/><w:noWrap/>",
        "<w:tcMar><w:top w:w=\"100\" w:type=\"dxa\"/>",
        "<w:left w:w=\"120\" w:type=\"dxa\"/><w:bottom w:w=\"140\" w:type=\"dxa\"/>",
        "<w:right w:w=\"160\" w:type=\"dxa\"/></w:tcMar>",
        "<w:textDirection w:val=\"tbRl\"/><w:tcFitText/><w:vAlign w:val=\"center\"/>",
        "</w:tcPr>"
    )));
    assert!(xml.contains(concat!(
        "<w:noWrap w:val=\"0\"/><w:textDirection w:val=\"lrTbV\"/>",
        "<w:tcFitText w:val=\"0\"/><w:vAlign w:val=\"bottom\"/>"
    )));

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn vertically_merged_cells_preserve_source_cell_format_on_continuations()
-> Result<(), Box<dyn Error>> {
    let source = r#"@table(columns: [1in]) {
  @row {
    @cell(
      row_span: 2,
      margins: { left: 3pt },
      borders: { right: { style: .single } },
      shading: { fill: #010203, pattern: .clear },
      vertical_alignment: .top,
      text_direction: .bottom_to_top,
      wrap: false,
      fit_text: true
    ) [Merged]
  }
  @row {}
}
"#;
    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let second = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, second);

    let xml = zip_entry_text(&first, "word/document.xml")?;
    assert_eq!(xml.matches("<w:vMerge w:val=\"restart\"/>").count(), 1);
    assert_eq!(xml.matches("<w:vMerge w:val=\"continue\"/>").count(), 1);
    for expected in [
        "<w:right w:val=\"single\"/>",
        "<w:shd w:val=\"clear\" w:fill=\"010203\"/>",
        "<w:noWrap/>",
        "<w:left w:w=\"60\" w:type=\"dxa\"/>",
        "<w:textDirection w:val=\"btLr\"/>",
        "<w:tcFitText/>",
        "<w:vAlign w:val=\"top\"/>",
    ] {
        assert_eq!(
            xml.matches(expected).count(),
            2,
            "continuation did not preserve {expected}"
        );
    }

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_table_row_and_cell_formatting_never_writes() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@table(columns: [1in], alignment: .middle) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in], indent: -1pt) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in], cell_margins: {}) { @row { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in], borders: { diagonal: { style: .single } }) { @row { @cell [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row(height: { rule: .exact }) { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row(allow_split: 1) { @cell [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(margins: {}) [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(borders: { future: { style: .single } }) [x] } }\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(vertical_alignment: .middle) [x] } }\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(wrap: true, wrap: false) [x] } }\n",
            DiagnosticCode::DuplicateTableCellField,
        ),
    ];
    for (source, expected_code) in cases {
        let sentinel = b"invalid table formatting must not write".to_vec();
        let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("invalid table formatting compiled").into()),
        };
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code() == expected_code),
            "missing {expected_code} for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.into_output().into_inner(), sentinel);
    }
    Ok(())
}
#[test]
fn nested_table_and_row_control_flow_preserves_scope_spans_and_occupancy()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "enum Kind { normal, alt }\n",
        "params {\n",
        "  groups: list<{\n",
        "    enabled: bool,\n",
        "    kind: Kind,\n",
        "    cells: list<{ show: bool, kind: Kind, text: string }>\n",
        "  }>\n",
        "}\n",
        "---\n",
        "@table(columns: [1in, 1in, 1in]) {\n",
        "  @for group in params.groups {\n",
        "    @if group.enabled {\n",
        "      @match group.kind {\n",
        "        .normal => {\n",
        "          @row {\n",
        "            @for entry in group.cells {\n",
        "              @if entry.show {\n",
        "                @match entry.kind {\n",
        "                  .normal => { @cell(row_span: 2) [@entry.text] }\n",
        "                  Kind.alt => { @cell(column_span: 2) [ALT @entry.text] }\n",
        "                }\n",
        "              }\n",
        "            }\n",
        "          }\n",
        "        }\n",
        "        .alt => { @row { @cell(column_span: 2) [Group alt] } }\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(concat!(
        r#"{"groups":["#,
        r#"{"enabled":true,"kind":"normal","cells":["#,
        r#"{"show":true,"kind":"normal","text":"A"},"#,
        r#"{"show":false,"kind":"normal","text":"Hidden"},"#,
        r#"{"show":true,"kind":"alt","text":"B"}]},"#,
        r#"{"enabled":false,"kind":"alt","cells":[]},"#,
        r#"{"enabled":true,"kind":"alt","cells":[]}"#,
        r#"]}"#,
    ))?;
    let bytes = compile_table_with_inputs(source, &inputs)?;
    let xml = zip_entry_text(&bytes, "word/document.xml")?;

    assert_eq!(xml.matches("<w:tr>").count(), 2);
    assert_eq!(xml.matches("<w:tc>").count(), 4);
    assert_eq!(xml.matches("<w:gridSpan w:val=\"2\"/>").count(), 2);
    assert_eq!(xml.matches("<w:vMerge w:val=\"restart\"/>").count(), 1);
    assert_eq!(xml.matches("<w:vMerge w:val=\"continue\"/>").count(), 1);
    for text in ["A", "ALT B", "Group alt"] {
        assert!(xml.contains(&format!("<w:t>{text}</w:t>")), "{text}");
    }
    assert!(!xml.contains("Hidden"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn dynamic_table_zero_rows_has_a_defined_header_only_and_no_header_failure()
-> Result<(), Box<dyn Error>> {
    let with_header = concat!(
        "---\n",
        "params { rows: list<string> }\n",
        "---\n",
        "@table(columns: [1in]) {\n",
        "  @thead { @cell [Name] }\n",
        "  @for item in params.rows { @row { @cell [@item] } }\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(r#"{"rows":[]}"#)?;
    let bytes = compile_table_with_inputs(with_header, &inputs)?;
    let xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert_eq!(xml.matches("<w:tr>").count(), 1);
    assert_eq!(xml.matches("<w:tc>").count(), 1);
    assert!(xml.contains("<w:t>Name</w:t>"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );

    let without_header = concat!(
        "---\n",
        "params { rows: list<string> }\n",
        "---\n",
        "@table(columns: [1in]) {\n",
        "  @for item in params.rows { @row { @cell [@item] } }\n",
        "}\n",
    );
    let sentinel = b"zero rows must not write".to_vec();
    let failure = match Compiler::new().build_with_inputs(
        without_header,
        &inputs,
        &NoTableAssets,
        Cursor::new(sentinel.clone()),
    ) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("headerless zero-row table compiled").into()),
    };
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| { diagnostic.code() == DiagnosticCode::InvalidTableArgument })
    );
    assert_eq!(failure.into_output().into_inner(), sentinel);
    Ok(())
}

#[test]
fn dynamic_table_expansion_budget_failure_never_writes() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@table(columns: [1in]) {\n",
        "  @for item in 1..=30000 {\n",
        "    @row { @cell [@item] }\n",
        "  }\n",
        "}\n",
    );
    let sentinel = b"table expansion failure must not write".to_vec();
    let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("oversized dynamic table compiled").into()),
    };
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| { diagnostic.code() == DiagnosticCode::ExpansionBudgetExceeded })
    );
    assert_eq!(failure.into_output().into_inner(), sentinel);
    Ok(())
}

#[test]
fn dedicated_table_body_supports_a_wide_bounded_occupancy_grid() -> Result<(), Box<dyn Error>> {
    const COLUMN_COUNT: usize = 1_024;
    let columns = std::iter::repeat_n("1pt", COLUMN_COUNT)
        .collect::<Vec<_>>()
        .join(", ");
    let cells = std::iter::repeat_n("@cell [x]\n", COLUMN_COUNT).collect::<String>();
    let source = format!("@table(columns: [{columns}]) {{\n@row {{\n{cells}}}\n}}\n");
    let bytes = Compiler::new()
        .build(&source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert_eq!(xml.matches("<w:gridCol ").count(), COLUMN_COUNT);
    assert_eq!(xml.matches("<w:tc>").count(), COLUMN_COUNT);

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn dedicated_table_header_order_and_legacy_body_mixing_never_write() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            concat!(
                "@table(columns: [1in]) {\n",
                "  @row { @cell [Body] }\n",
                "  @thead { @cell [Late] }\n",
                "}\n",
            ),
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            concat!(
                "@table(columns: [1in]) {\n",
                "  @thead { @cell [First] }\n",
                "  @thead { @cell [Second] }\n",
                "}\n",
            ),
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            concat!(
                "@table(columns: [1in], rows: [[\"legacy\"]]) {\n",
                "  @row { @cell [Body] }\n",
                "}\n",
            ),
            DiagnosticCode::UnsupportedTableArgument,
        ),
    ];
    for (source, expected_code) in cases {
        let sentinel = b"invalid table body must not write".to_vec();
        let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("invalid table body compiled").into()),
        };
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code() == expected_code),
            "missing {expected_code} for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.into_output().into_inner(), sentinel);
    }
    Ok(())
}
#[test]
fn table_occupancy_limit_rejects_the_grid_before_writing() -> Result<(), Box<dyn Error>> {
    const COLUMN_COUNT: usize = 1_001;
    const ROW_COUNT: usize = 1_000;
    let columns = std::iter::repeat_n("1pt", COLUMN_COUNT)
        .collect::<Vec<_>>()
        .join(", ");
    let rows = "@row {}\n".repeat(ROW_COUNT);
    let source = format!("@table(columns: [{columns}]) {{\n{rows}}}\n");
    let sentinel = b"oversized occupancy grid must not write".to_vec();
    let failure = match Compiler::new().build(&source, Cursor::new(sentinel.clone())) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("oversized occupancy grid compiled").into()),
    };
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| { diagnostic.code() == DiagnosticCode::InvalidTableSpan })
    );
    assert_eq!(failure.into_output().into_inner(), sentinel);
    Ok(())
}
