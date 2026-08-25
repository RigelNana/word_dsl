use super::*;
#[test]
fn page_count_and_toc_fields_emit_deterministic_schema_valid_parts() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [第 {{ word.page_number() }} 页，共 {{ word.page_count() }} 页]\n",
        "word.toc(\n",
        "  levels: 1..=3,\n",
        "  include_page_numbers: true,\n",
        "  hyperlinks: true,\n",
        ")\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/settings.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let settings_xml = zip_entry_text(&first_bytes, "word/settings.xml")?;
    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert_eq!(document_xml.matches("<w:fldSimple").count(), 2);
    assert!(
        document_xml.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\"></w:fldSimple>")
    );
    assert!(
        document_xml
            .contains("<w:fldSimple w:instr=\" NUMPAGES \" w:dirty=\"true\"></w:fldSimple>")
    );
    assert!(document_xml.contains(
        "<w:instrText xml:space=\"preserve\"> TOC \\o &quot;1-3&quot; \\h \\z \\u </w:instrText>"
    ));
    assert!(document_xml.contains("<w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/>"));
    assert!(document_xml.contains(
        "<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:fldChar w:fldCharType=\"end\"/>"
    ));
    assert!(!document_xml.contains(">1</w:t>"));
    assert!(!document_xml.contains(">3</w:t>"));
    assert_eq!(
        settings_xml,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:updateFields w:val=\"true\"/></w:settings>"
    );
    assert!(relationships_xml.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\""
    ));
    assert!(content_types_xml.contains(
        "PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\""
    ));

    let no_links = compiler
        .build(
            "word.toc(levels: 2..=4, include_page_numbers: false, hyperlinks: false)\n",
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let no_links_xml = zip_entry_text(&no_links, "word/document.xml")?;
    assert!(no_links_xml.contains(
        "<w:instrText xml:space=\"preserve\"> TOC \\o &quot;2-4&quot; \\n \\z \\u </w:instrText>"
    ));
    assert!(!no_links_xml.contains("\\h"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn invalid_fields_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "word.toc(include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::MissingFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, levels: 2..=4, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::DuplicateFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true, leader: dots)\n",
            DiagnosticCode::UnsupportedFieldArgument,
        ),
        (
            "word.toc(levels: 0..=3, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 3..=1, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 1..=10, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, include_page_numbers: yes, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "paragraph [{{ word.section_pages() }}]\n",
            DiagnosticCode::UnsupportedFieldCall,
        ),
        (
            "paragraph [{{ word.page_number(format: decimal) }}]\n",
            DiagnosticCode::UnsupportedFieldArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid field compiled successfully: {source:?}"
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
