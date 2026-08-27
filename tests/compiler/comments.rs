use super::*;

#[test]
fn legacy_comments_emit_deterministic_schema_valid_ooxml() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [Before [[comment(author: \"Alice\", initials: \"AL\") [**reviewed**] {\n",
        "  paragraph [Please revise page {{ word.page_number() }}.]\n",
        "  list(kind: unordered) { item [First item] }\n",
        "  table(columns: [1in], rows: [[\"Cell\"]])\n",
        "}] after and [[comment(author: \"Bob\") [second] { paragraph [Second body.] }].]\n",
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
            "word/comments.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains(concat!(
        "<w:commentRangeStart w:id=\"0\"/>",
        "<w:r><w:rPr><w:b/></w:rPr><w:t>reviewed</w:t></w:r>",
        "<w:commentRangeEnd w:id=\"0\"/>",
        "<w:r><w:commentReference w:id=\"0\"/></w:r>",
    )));
    assert!(document_xml.contains(concat!(
        "<w:commentRangeStart w:id=\"1\"/>",
        "<w:r><w:t>second</w:t></w:r>",
        "<w:commentRangeEnd w:id=\"1\"/>",
        "<w:r><w:commentReference w:id=\"1\"/></w:r>",
    )));
    assert_eq!(document_xml.matches("<w:commentRangeStart").count(), 2);
    assert_eq!(document_xml.matches("<w:commentRangeEnd").count(), 2);
    assert_eq!(document_xml.matches("<w:commentReference").count(), 2);

    let comments_xml = zip_entry_text(&first_bytes, "word/comments.xml")?;
    assert!(comments_xml.starts_with(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:comments xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        "<w:comment w:id=\"0\" w:author=\"Alice\" w:initials=\"AL\">",
    )));
    assert!(
        comments_xml.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\"></w:fldSimple>")
    );
    assert!(comments_xml.contains("<w:numPr>"));
    assert!(comments_xml.contains("<w:t>First item</w:t>"));
    assert!(comments_xml.contains("<w:tbl>"));
    assert!(comments_xml.contains("<w:t>Cell</w:t>"));
    assert!(
        comments_xml
            .contains("<w:comment w:id=\"1\" w:author=\"Bob\"><w:p><w:r><w:t>Second body.</w:t>")
    );
    assert!(!comments_xml.contains("w:initials=\"Bob\""));

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"comments.xml\""
    ));
    let content_types = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types.contains(
        "PartName=\"/word/comments.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml\""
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
fn comment_images_use_comment_local_relationships() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [[[comment(author: \"Alice\") [Anchor] {\n",
        "  image(source: \"logo.png\", size: (width: 20mm, height: 10mm), alt: \"Comment image\")\n",
        "  paragraph [Image caption.]\n",
        "}]]\n",
    );
    let compiled =
        Compiler::new().build_with_assets(source, &CommentAssets, Cursor::new(Vec::new()))?;
    assert_eq!(
        compiled.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/comments.xml",
            "word/_rels/comments.xml.rels",
            "word/media/image1.png",
        ]
    );
    let bytes = compiled.into_output().into_inner();
    let document_relationships = zip_entry_text(&bytes, "word/_rels/document.xml.rels")?;
    assert!(document_relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"comments.xml\""
    ));
    let comment_relationships = zip_entry_text(&bytes, "word/_rels/comments.xml.rels")?;
    assert!(comment_relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\""
    ));
    let comments_xml = zip_entry_text(&bytes, "word/comments.xml")?;
    assert!(comments_xml.contains("r:embed=\"rId1\""));
    assert!(comments_xml.contains("descr=\"Comment image\""));
    assert!(comments_xml.contains("<w:t>Image caption.</w:t>"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn comment_and_bookmark_ranges_share_boundaries_without_losing_order() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "paragraph [[[comment(author: \"A\") [Before ",
        "[[bookmark(name: \"inside\") [target]] after] { paragraph [body] }]]\n",
        "paragraph [See {{ word.ref(name: \"inside\") }}.]\n",
    );
    let bytes = Compiler::new()
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let document_xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert!(document_xml.contains(concat!(
        "<w:commentRangeStart w:id=\"0\"/>",
        "<w:r><w:t xml:space=\"preserve\">Before </w:t></w:r>",
        "<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/>",
        "<w:r><w:t>target</w:t></w:r>",
        "<w:bookmarkEnd w:id=\"0\"/>",
        "<w:r><w:t xml:space=\"preserve\"> after</w:t></w:r>",
        "<w:commentRangeEnd w:id=\"0\"/>",
        "<w:r><w:commentReference w:id=\"0\"/></w:r>",
    )));
    assert!(document_xml.contains("w:instr=\" REF DslBookmark1 \\h \""));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn plain_comment_word_preserves_the_no_comment_package_path() -> Result<(), Box<dyn Error>> {
    let compiled = Compiler::new().build(
        "paragraph [The comment word remains plain text.]\n",
        Cursor::new(Vec::new()),
    )?;
    assert_eq!(
        compiled.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let bytes = compiled.into_output().into_inner();
    let document_xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:t>The comment word remains plain text.</w:t>"));
    assert!(!document_xml.contains("commentRange"));
    Ok(())
}

#[test]
fn invalid_comment_shapes_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>>
{
    let cases = [
        (
            "paragraph [[[comment() [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::MissingCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"A\", author: \"B\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::DuplicateCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"A\", initials: \"AA\", initials: \"AB\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::DuplicateCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"A\", date: \"today\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::UnsupportedCommentArgument,
        ),
        (
            "paragraph [[[comment(author: 1) [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::InvalidCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::InvalidCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"A\", initials: \"\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::InvalidCommentArgument,
        ),
        (
            "paragraph [[[comment(author: \"\\u{1}\") [anchor] { paragraph [body] }]]\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
        (
            "paragraph [[[comment(author: \"A\") [] { paragraph [body] }]]\n",
            DiagnosticCode::EmptyCommentAnchor,
        ),
        (
            "paragraph [[[comment(author: \"A\") [anchor] {}]]\n",
            DiagnosticCode::EmptyCommentBody,
        ),
        (
            concat!(
                "section {\n",
                "  header(kind: default) {\n",
                "    paragraph [[[comment(author: \"A\") [anchor] { paragraph [body] }]]\n",
                "  }\n",
                "}\n",
            ),
            DiagnosticCode::CommentInUnsupportedStory,
        ),
        (
            concat!(
                "paragraph [note(kind: footnote) {\n",
                "  paragraph [[[comment(author: \"A\") [anchor] { paragraph [body] }]]\n",
                "}]\n",
            ),
            DiagnosticCode::CommentInUnsupportedStory,
        ),
        (
            concat!(
                "paragraph [[[comment(author: \"A\") [before ",
                "[[comment(author: \"B\") [nested] { paragraph [inner body] }] after] ",
                "{ paragraph [outer body] }]]\n",
            ),
            DiagnosticCode::NestedComment,
        ),
        (
            concat!(
                "paragraph [[[comment(author: \"A\") [anchor] {\n",
                "  paragraph [[[comment(author: \"B\") [nested] { paragraph [body] }]]\n",
                "}]]\n",
            ),
            DiagnosticCode::NestedComment,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid comment compiled successfully: {source:?}"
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

struct CommentAssets;

impl AssetStore for CommentAssets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "logo.png" => Ok(TEST_PNG.to_vec()),
            _ => Err("test asset not found"),
        }
    }
}
