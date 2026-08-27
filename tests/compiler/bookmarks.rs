use super::*;

#[test]
fn bookmarks_and_references_emit_deterministic_schema_valid_ooxml() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [See {{ word.ref(name: \"sales_table\") }} on page ",
        "{{ word.page_ref(name: \"sales_table\") }}.]\n",
        "paragraph [Before [[bookmark(name: \"sales_table\") [Gross **sales** table]] after.]\n",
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
    assert!(document_xml.contains(
        "<w:fldSimple w:instr=\" REF DslBookmark1 \\h \" w:dirty=\"true\"></w:fldSimple>"
    ));
    assert!(document_xml.contains(
        "<w:fldSimple w:instr=\" PAGEREF DslBookmark1 \\h \" w:dirty=\"true\"></w:fldSimple>"
    ));
    assert!(document_xml.contains(concat!(
        "<w:t xml:space=\"preserve\">Before </w:t></w:r>",
        "<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/>",
        "<w:r><w:t xml:space=\"preserve\">Gross </w:t></w:r>",
        "<w:r><w:rPr><w:b/></w:rPr><w:t>sales</w:t></w:r>",
        "<w:r><w:t xml:space=\"preserve\"> table</w:t></w:r>",
        "<w:bookmarkEnd w:id=\"0\"/>",
        "<w:r><w:t xml:space=\"preserve\"> after.</w:t>",
    )));
    assert_eq!(document_xml.matches("<w:bookmarkStart").count(), 1);
    assert_eq!(document_xml.matches("<w:bookmarkEnd").count(), 1);
    assert!(!document_xml.contains("sales_table"));

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert_eq!(relationships.matches("<Relationship ").count(), 1);
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\""
    ));

    let bookmark_only = compiler.build(
        "paragraph [[[bookmark(name: \"only\") [Target]]]\n",
        Cursor::new(Vec::new()),
    )?;
    assert_eq!(
        bookmark_only.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let bookmark_only_xml = zip_entry_text(
        &bookmark_only.into_output().into_inner(),
        "word/document.xml",
    )?;
    assert!(bookmark_only_xml.contains(
        "<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/><w:r><w:t>Target</w:t></w:r><w:bookmarkEnd w:id=\"0\"/>"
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
fn multiple_bookmarks_receive_stable_unique_ids_and_names() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [[[bookmark(name: \"first\") [One]] and ",
        "[[bookmark(name: \"second\") [Two]]]\n",
        "paragraph [{{ word.ref(name: \"second\") }} {{ word.page_ref(name: \"first\") }}]\n",
    );
    let bytes = Compiler::new()
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let document_xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/>"));
    assert!(document_xml.contains("<w:bookmarkEnd w:id=\"0\"/>"));
    assert!(document_xml.contains("<w:bookmarkStart w:id=\"1\" w:name=\"DslBookmark2\"/>"));
    assert!(document_xml.contains("<w:bookmarkEnd w:id=\"1\"/>"));
    assert!(document_xml.contains("w:instr=\" REF DslBookmark2 \\h \""));
    assert!(document_xml.contains("w:instr=\" PAGEREF DslBookmark1 \\h \""));
    assert!(!document_xml.contains("name=\"first\""));
    assert!(!document_xml.contains("name=\"second\""));
    Ok(())
}

#[test]
fn bookmarks_in_headers_are_global_reference_targets() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "section {\n",
        "  header(kind: default) {\n",
        "    paragraph [[[bookmark(name: \"header_target\") [Header target]]]\n",
        "  }\n",
        "  paragraph [See {{ word.ref(name: \"header_target\") }}.]\n",
        "}\n",
    );
    let bytes = Compiler::new()
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let document_xml = zip_entry_text(&bytes, "word/document.xml")?;
    let header_xml = zip_entry_text(&bytes, "word/header1.xml")?;
    assert!(document_xml.contains("w:instr=\" REF DslBookmark1 \\h \""));
    assert!(header_xml.contains("<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/>"));
    assert!(header_xml.contains("<w:bookmarkEnd w:id=\"0\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_bookmarks_and_unresolved_references_fail_without_writing() -> Result<(), Box<dyn Error>>
{
    let cases = [
        (
            "paragraph [[[bookmark() [target]]]\n",
            DiagnosticCode::MissingBookmarkArgument,
        ),
        (
            "paragraph [[[bookmark(name: \"x\", name: \"y\") [target]]]\n",
            DiagnosticCode::DuplicateBookmarkArgument,
        ),
        (
            "paragraph [[[bookmark(name: \"x\", format: hidden) [target]]]\n",
            DiagnosticCode::UnsupportedBookmarkArgument,
        ),
        (
            "paragraph [[[bookmark(name: \"\") [target]]]\n",
            DiagnosticCode::InvalidBookmarkArgument,
        ),
        (
            "paragraph [[[bookmark(name: \"empty\") []]]\n",
            DiagnosticCode::EmptyBookmark,
        ),
        (
            concat!(
                "paragraph [[[bookmark(name: \"same\") [first]]]\n",
                "paragraph [[[bookmark(name: \"same\") [second]]]\n",
            ),
            DiagnosticCode::DuplicateBookmark,
        ),
        (
            "paragraph [{{ word.ref(name: \"missing\") }}]\n",
            DiagnosticCode::UndefinedBookmark,
        ),
        (
            "paragraph [{{ word.page_ref(name: \"missing\") }}]\n",
            DiagnosticCode::UndefinedBookmark,
        ),
        (
            "paragraph [{{ word.ref() }}]\n",
            DiagnosticCode::MissingFieldArgument,
        ),
        (
            "paragraph [{{ word.ref(name: \"x\", name: \"y\") }}]\n",
            DiagnosticCode::DuplicateFieldArgument,
        ),
        (
            "paragraph [{{ word.ref(target: \"x\") }}]\n",
            DiagnosticCode::UnsupportedFieldArgument,
        ),
        (
            "paragraph [{{ word.page_ref(name: \"\") }}]\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            concat!(
                "paragraph [note(kind: footnote) {\n",
                "  paragraph [Before [[bookmark(name: \"inside_note\") [target]] after]\n",
                "}]\n",
            ),
            DiagnosticCode::BookmarkInUnsupportedStory,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid bookmark compiled successfully: {source:?}"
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
