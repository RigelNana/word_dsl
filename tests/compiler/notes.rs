use super::*;

#[test]
fn footnotes_and_endnotes_emit_deterministic_schema_valid_parts() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [Alpha note(kind: footnote) {\n",
        "  paragraph [First **footnote** with {{ word.page_number() }}.]\n",
        "  list(kind: unordered) { item [Listed note content] }\n",
        "  table(columns: [1in], rows: [[\"Note cell\"]])\n",
        "} omega; note(kind: footnote) { paragraph [Second footnote.] } tail.]\n",
        "paragraph [Beta note(kind: endnote) { paragraph [First endnote.] }.]\n",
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
            "word/numbering.xml",
            "word/settings.xml",
            "word/footnotes.xml",
            "word/endnotes.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document.contains("<w:footnoteReference w:id=\"1\"/>"));
    assert!(document.contains("<w:endnoteReference w:id=\"1\"/>"));
    assert!(document.contains("<w:footnoteReference w:id=\"2\"/>"));
    assert_eq!(document.matches("<w:footnoteReference").count(), 2);
    assert_eq!(document.matches("<w:endnoteReference").count(), 1);

    let footnotes = zip_entry_text(&first_bytes, "word/footnotes.xml")?;
    assert!(footnotes.starts_with(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        "<w:footnote w:type=\"separator\" w:id=\"-1\">",
    )));
    assert!(footnotes.contains(
        "<w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
    ));
    assert_eq!(footnotes.matches("<w:footnote w:id=\"").count(), 2);
    assert!(
        footnotes
            .contains("<w:footnote w:id=\"1\"><w:p><w:r><w:footnoteReference w:id=\"1\"/></w:r>")
    );
    assert!(footnotes.contains("<w:rPr><w:b/></w:rPr><w:t>footnote</w:t>"));
    assert!(footnotes.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\"></w:fldSimple>"));
    assert!(footnotes.contains("<w:numPr>"));
    assert!(footnotes.contains("<w:t>Listed note content</w:t>"));
    assert!(footnotes.contains("<w:tbl>"));
    assert!(footnotes.contains("<w:t>Note cell</w:t>"));
    assert!(
        footnotes
            .contains("<w:footnote w:id=\"2\"><w:p><w:r><w:footnoteReference w:id=\"2\"/></w:r>")
    );

    let endnotes = zip_entry_text(&first_bytes, "word/endnotes.xml")?;
    assert!(endnotes.contains(
        "<w:endnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:endnote>"
    ));
    assert!(endnotes.contains(
        "<w:endnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>"
    ));
    assert_eq!(endnotes.matches("<w:endnote w:id=\"").count(), 1);
    assert!(endnotes.contains(
        "<w:endnote w:id=\"1\"><w:p><w:r><w:endnoteReference w:id=\"1\"/></w:r><w:r><w:t>First endnote.</w:t>"
    ));

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships.contains(
        "Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes\" Target=\"footnotes.xml\""
    ));
    assert!(relationships.contains(
        "Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes\" Target=\"endnotes.xml\""
    ));
    let content_types = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types.contains(
        "PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\""
    ));
    assert!(content_types.contains(
        "PartName=\"/word/endnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml\""
    ));
    let settings = zip_entry_text(&first_bytes, "word/settings.xml")?;
    assert!(settings.contains("<w:updateFields w:val=\"true\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn note_images_use_note_local_relationships() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [Body note(kind: footnote) {\n",
        "  image(source: \"logo.png\", size: (width: 20mm, height: 10mm), alt: \"Note image\")\n",
        "  paragraph [Image caption.]\n",
        "}]\n",
    );
    let compiled =
        Compiler::new().build_with_assets(source, &NoteAssets, Cursor::new(Vec::new()))?;
    assert_eq!(
        compiled.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/footnotes.xml",
            "word/_rels/footnotes.xml.rels",
            "word/media/image1.png",
        ]
    );
    let bytes = compiled.into_output().into_inner();
    let document_relationships = zip_entry_text(&bytes, "word/_rels/document.xml.rels")?;
    assert!(document_relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes\" Target=\"footnotes.xml\""
    ));
    let note_relationships = zip_entry_text(&bytes, "word/_rels/footnotes.xml.rels")?;
    assert!(note_relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\""
    ));
    let footnotes = zip_entry_text(&bytes, "word/footnotes.xml")?;
    assert!(footnotes.contains("r:embed=\"rId1\""));
    assert!(footnotes.contains("descr=\"Note image\""));
    assert!(footnotes.contains("<w:t>Image caption.</w:t>"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_note_shapes_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "paragraph [x note() { paragraph [body] }]\n",
            DiagnosticCode::MissingNoteArgument,
        ),
        (
            "paragraph [x note(kind: footnote, kind: endnote) { paragraph [body] }]\n",
            DiagnosticCode::DuplicateNoteArgument,
        ),
        (
            "paragraph [x note(kind: margin) { paragraph [body] }]\n",
            DiagnosticCode::InvalidNoteArgument,
        ),
        (
            "paragraph [x note(kind: footnote, format: decimal) { paragraph [body] }]\n",
            DiagnosticCode::UnsupportedNoteArgument,
        ),
        (
            "paragraph [x note(kind: footnote) {}]\n",
            DiagnosticCode::EmptyNote,
        ),
        (
            concat!(
                "section {\n",
                "  header(kind: default) {\n",
                "    paragraph [x note(kind: footnote) { paragraph [body] }]\n",
                "  }\n",
                "}\n",
            ),
            DiagnosticCode::NoteInUnsupportedStory,
        ),
        (
            concat!(
                "paragraph [x note(kind: footnote) {\n",
                "  paragraph [nested note(kind: endnote) { paragraph [body] }]\n",
                "}]\n",
            ),
            DiagnosticCode::NestedNote,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let Err(BuildError::InvalidSource(failure)) = result else {
            return Err(io::Error::other(format!(
                "invalid note compiled successfully: {source:?}"
            ))
            .into());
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

struct NoteAssets;

impl AssetStore for NoteAssets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "logo.png" => Ok(TEST_PNG.to_vec()),
            _ => Err("test asset not found"),
        }
    }
}
