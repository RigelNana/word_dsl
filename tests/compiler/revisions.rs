use super::*;

#[test]
fn inline_revisions_emit_deterministic_schema_valid_ooxml() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [Before [[revision(kind: delete, author: \"Alice\", date: \"2026-08-25T10:30:00Z\") [old **bold** *italic* __under__ ^up^ ~down~ ~~strike~~]] ",
        "[[revision(kind: insert, author: \"Bob\") [new **bold** text]] after]\n",
    );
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

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(
        document_xml
            .contains("<w:del w:id=\"0\" w:author=\"Alice\" w:date=\"2026-08-25T10:30:00Z\">")
    );
    assert!(document_xml.contains("<w:ins w:id=\"1\" w:author=\"Bob\">"));
    assert_eq!(document_xml.matches("<w:del ").count(), 1);
    assert_eq!(document_xml.matches("<w:ins ").count(), 1);
    assert!(document_xml.contains("<w:delText xml:space=\"preserve\">old </w:delText>"));
    assert!(document_xml.contains("<w:rPr><w:b/></w:rPr><w:delText>bold</w:delText>"));
    assert!(document_xml.contains("<w:rPr><w:i/></w:rPr><w:delText>italic</w:delText>"));
    assert!(
        document_xml.contains("<w:rPr><w:u w:val=\"single\"/></w:rPr><w:delText>under</w:delText>")
    );
    assert!(document_xml.contains("<w:vertAlign w:val=\"superscript\"/>"));
    assert!(document_xml.contains("<w:vertAlign w:val=\"subscript\"/>"));
    assert!(document_xml.contains("<w:strike/>"));
    assert!(!document_xml.contains("<w:delText>new"));
    let deleted_xml = document_xml
        .split_once("<w:del ")
        .and_then(|(_, tail)| tail.split_once("</w:del>"))
        .map(|(body, _)| body)
        .expect("one deletion wrapper");
    assert!(!deleted_xml.contains("<w:t"));
    let inserted_xml = document_xml
        .split_once("<w:ins ")
        .and_then(|(_, tail)| tail.split_once("</w:ins>"))
        .map(|(body, _)| body)
        .expect("one insertion wrapper");
    assert!(!inserted_xml.contains("<w:delText"));
    assert!(document_xml.contains(
        "<w:ins w:id=\"1\" w:author=\"Bob\"><w:r><w:t xml:space=\"preserve\">new </w:t>"
    ));
    assert!(document_xml.contains(concat!(
        "</w:del>",
        "<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>",
        "<w:ins"
    )));
    assert!(!document_xml.contains("trackRevisions"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn plain_revision_word_preserves_the_no_revision_package_path() -> Result<(), Box<dyn Error>> {
    let compiled = Compiler::new().build(
        "paragraph [The revision word remains plain text.]\n",
        Cursor::new(Vec::new()),
    )?;
    assert_eq!(
        compiled.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let document_xml = zip_entry_text(&compiled.into_output().into_inner(), "word/document.xml")?;
    assert!(document_xml.contains("<w:t>The revision word remains plain text.</w:t>"));
    assert!(!document_xml.contains("<w:ins"));
    assert!(!document_xml.contains("<w:del"));
    Ok(())
}

#[test]
fn invalid_revision_shapes_report_specific_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "paragraph [[[revision(author: \"A\") [text]]]\n",
            DiagnosticCode::MissingRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert) [text]]]\n",
            DiagnosticCode::MissingRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, kind: delete, author: \"A\") [text]]]\n",
            DiagnosticCode::DuplicateRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"A\", initials: \"AA\") [text]]]\n",
            DiagnosticCode::UnsupportedRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: replace, author: \"A\") [text]]]\n",
            DiagnosticCode::InvalidRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, author: 1) [text]]]\n",
            DiagnosticCode::InvalidRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"\") [text]]]\n",
            DiagnosticCode::InvalidRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"A\", date: \"today\") [text]]]\n",
            DiagnosticCode::InvalidRevisionArgument,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"A\") []]]\n",
            DiagnosticCode::EmptyRevision,
        ),
        (
            concat!(
                "paragraph [[[revision(kind: insert, author: \"A\") [before ",
                "[[revision(kind: delete, author: \"B\") [nested]] after]]]\n",
            ),
            DiagnosticCode::NestedRevision,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"A\") [{{ word.page_number() }}]]]\n",
            DiagnosticCode::UnsupportedRevisionContent,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"A\") [[[bookmark(name: \"b\") [text]]]]]\n",
            DiagnosticCode::UnsupportedRevisionContent,
        ),
        (
            concat!(
                "paragraph [[[revision(kind: insert, author: \"A\") [",
                "[[comment(author: \"B\") [anchor] { paragraph [body] }]]]]\n",
            ),
            DiagnosticCode::UnsupportedRevisionContent,
        ),
        (
            concat!(
                "paragraph [[[revision(kind: insert, author: \"A\") [",
                "note(kind: footnote) { paragraph [body] }]]]\n",
            ),
            DiagnosticCode::UnsupportedRevisionContent,
        ),
        (
            concat!(
                "paragraph [[[comment(author: \"A\") [anchor] {\n",
                "  paragraph [[[revision(kind: insert, author: \"B\") [text]]]\n",
                "}]]\n",
            ),
            DiagnosticCode::RevisionInUnsupportedStory,
        ),
        (
            concat!(
                "section {\n",
                "  header(kind: default) {\n",
                "    paragraph [[[revision(kind: insert, author: \"A\") [text]]]\n",
                "  }\n",
                "}\n",
            ),
            DiagnosticCode::RevisionInUnsupportedStory,
        ),
        (
            concat!(
                "paragraph [note(kind: footnote) {\n",
                "  paragraph [[[revision(kind: insert, author: \"A\") [text]]]\n",
                "}]\n",
            ),
            DiagnosticCode::RevisionInUnsupportedStory,
        ),
        (
            "paragraph [[[revision(kind: insert, author: \"\\u{1}\") [text]]]\n",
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
                    "invalid revision compiled successfully: {source:?}"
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
