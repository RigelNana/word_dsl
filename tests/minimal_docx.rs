use std::error::Error;
use std::io::{Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{Emitter, PackagePlan, Paragraph, Text, WordDocument};
use zip::ZipArchive;

#[test]
fn emits_a_deterministic_minimal_word_package() -> Result<(), Box<dyn Error>> {
    let text = Text::new("Hello, & Word <1>.")?;
    let document = WordDocument::new().with_paragraph(Paragraph::new(text));
    let package = PackagePlan::new(document);

    let first = Emitter::new(Cursor::new(Vec::new())).emit(&package)?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml",]
    );
    let first_bytes = first.into_output().into_inner();
    let second_bytes = Emitter::new(Cursor::new(Vec::new()))
        .emit(&package)?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, second_bytes);

    let mut archive = ZipArchive::new(Cursor::new(first_bytes))?;
    assert_eq!(archive.len(), 3);
    for (index, expected) in ["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
        .iter()
        .enumerate()
    {
        assert_eq!(archive.by_index(index)?.name(), *expected);
    }

    let mut content_types = String::new();
    archive
        .by_name("[Content_Types].xml")?
        .read_to_string(&mut content_types)?;
    assert_eq!(
        content_types,
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
            r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
            r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
            "</Types>"
        )
    );

    let mut relationships = String::new();
    archive
        .by_name("_rels/.rels")?
        .read_to_string(&mut relationships)?;
    assert_eq!(
        relationships,
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#,
            "</Relationships>"
        )
    );

    let mut document_xml = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut document_xml)?;
    assert_eq!(
        document_xml,
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" w:conformance="transitional">"#,
            "<w:body><w:p><w:r><w:t>Hello, &amp; Word &lt;1&gt;.</w:t></w:r></w:p></w:body>",
            "</w:document>"
        )
    );
    Ok(())
}

#[test]
fn preserves_edge_whitespace_and_rejects_invalid_xml_text() -> Result<(), Box<dyn Error>> {
    let text = Text::new(" leading and trailing ")?;
    let document = WordDocument::new().with_paragraph(Paragraph::new(text));
    let package = PackagePlan::new(document);
    let bytes = Emitter::new(Cursor::new(Vec::new()))
        .emit(&package)?
        .into_output()
        .into_inner();

    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut document_xml = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut document_xml)?;
    assert!(document_xml.contains(r#"<w:t xml:space="preserve"> leading and trailing </w:t>"#));

    let invalid = Text::new("bad\u{0}").expect_err("NUL must be rejected before emission");
    assert_eq!(invalid.character(), '\u{0}');
    assert_eq!(invalid.character_index(), 3);
    Ok(())
}

#[test]
fn ooxmlsdk_accepts_the_emitted_package_and_schema() -> Result<(), Box<dyn Error>> {
    let text = Text::new("Hello, Word.")?;
    let document = WordDocument::new().with_paragraph(Paragraph::new(text));
    let package = PackagePlan::new(document);
    let bytes = Emitter::new(Cursor::new(Vec::new()))
        .emit(&package)?
        .into_output()
        .into_inner();

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
