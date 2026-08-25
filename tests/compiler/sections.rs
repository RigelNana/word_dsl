use super::*;
#[test]
fn explicit_sections_emit_deterministic_schema_valid_word_boundaries() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "section(page: (size: a4, margin: 25mm), columns: 1) {\n",
        "  paragraph [First section]\n",
        "}\n",
        "section(page: (size: a4, margin: 20mm), columns: 2) {\n",
        "  paragraph [Second section]\n",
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

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(xml.matches("<w:sectPr>").count(), 2);
    assert_eq!(xml.matches("<w:type w:val=\"nextPage\"/>").count(), 1);
    assert!(xml.contains(concat!(
        "<w:p><w:pPr><w:sectPr><w:type w:val=\"nextPage\"/>",
        "<w:pgSz w:w=\"11906\" w:h=\"16838\"/>",
        "<w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" ",
        "w:left=\"1417\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        "<w:cols w:num=\"1\"/></w:sectPr></w:pPr>",
        "<w:r><w:t>First section</w:t></w:r></w:p>",
    )));
    assert!(xml.ends_with(concat!(
        "<w:p><w:r><w:t>Second section</w:t></w:r></w:p>",
        "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>",
        "<w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" ",
        "w:left=\"1134\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        "<w:cols w:num=\"2\"/></w:sectPr></w:body></w:document>",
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
fn table_ended_and_empty_sections_receive_legal_boundary_paragraphs() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "section {\n",
        "  table(columns: [1in], rows: [[\"cell\"]])\n",
        "}\n",
        "section {}\n",
    );
    let compiled = CompiledDocx::compile(source)?;
    let xml = compiled.main_document_xml();
    let table_end = xml.find("</w:tbl>").expect("section-ending table");
    let boundary = xml
        .find("<w:p><w:pPr><w:sectPr><w:type w:val=\"nextPage\"/></w:sectPr></w:pPr>")
        .expect("generated section boundary paragraph");
    assert!(table_end < boundary);
    assert!(xml.ends_with("<w:sectPr></w:sectPr></w:body></w:document>"));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
