use super::*;

#[test]
fn block_and_inline_breaks_and_tabs_emit_deterministic_schema_valid_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@section(columns: 2) {\n",
        "  @p(tabs: [{ position: 2in, alignment: .end, leader: .dot }]) [Item @tab()$100]\n",
        "  第一行@br()第二行@br(clear: .all)After clear @br (parenthetical)\n",
        "  @column_break\n",
        "  第二列@tab()第二值\n",
        "  @page_break()\n",
        "  @p [Inline @page_break()split and @column_break()col]\n",
        "  @p [@ins(author: \"A\")[added @br()line @tab()tab]@del(author: \"B\")[old @br()line]]\n",
        "}\n",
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

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(xml.contains("<w:r><w:t xml:space=\"preserve\">Item </w:t></w:r><w:r><w:tab/></w:r><w:r><w:t>$100</w:t></w:r>"));
    assert!(
        xml.contains("<w:r><w:t>第一行</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>第二行</w:t></w:r>")
    );
    assert!(xml.contains("<w:r><w:br w:type=\"textWrapping\" w:clear=\"all\"/></w:r>"));
    assert!(xml.contains(
        "<w:r><w:br/></w:r><w:r><w:t xml:space=\"preserve\"> (parenthetical)</w:t></w:r>"
    ));
    assert!(xml.contains("<w:p><w:r><w:br w:type=\"column\"/></w:r></w:p>"));
    assert!(xml.contains("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"));
    assert_eq!(xml.matches("<w:br w:type=\"page\"/>").count(), 2);
    assert_eq!(xml.matches("<w:br w:type=\"column\"/>").count(), 2);
    assert_eq!(xml.matches("<w:tab/>").count(), 3);
    assert!(xml.contains("<w:ins w:id=\"0\" w:author=\"A\"><w:r><w:t xml:space=\"preserve\">added </w:t></w:r><w:r><w:br/></w:r><w:r><w:t xml:space=\"preserve\">line </w:t></w:r><w:r><w:tab/></w:r><w:r><w:t>tab</w:t></w:r></w:ins>"));
    assert!(xml.contains("<w:del w:id=\"1\" w:author=\"B\"><w:r><w:delText xml:space=\"preserve\">old </w:delText></w:r><w:r><w:br/></w:r><w:r><w:delText>line</w:delText></w:r></w:del>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn external_and_internal_links_work_across_stories_with_part_local_relationships()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params { label: string = \"Docs\" }\n",
        "component tag(text: string) -> inline [**@text**]\n",
        "---\n",
        "@section {\n",
        "  @header {\n",
        "    @p [@link(\"https://header.example/docs\", tooltip: \"Header docs\")[@tag(params.label)]]\n",
        "  }\n",
        "  @footer {\n",
        "    @p [@link(bookmark: \"appendix\", tooltip: \"Jump to appendix\")[Appendix]]\n",
        "  }\n",
        "  @p [Visit @link(\"https://example.com/a?x=1&y=2\")[Site A] and @link(url: \"https://example.com/a?x=1&y=2\")[Site A again] or @link(\"mailto:team@example.com\")[Email] or @link(\"tel:+15550100\")[Call].]\n",
        "  @p [Forward @link(bookmark: \"appendix\")[See **appendix**] and note @footnote {\n",
        "    @p [Footnote @link(\"https://note.example\")[ref]]\n",
        "  } and end @endnote {\n",
        "    @p [Endnote @link(\"https://endnote.example\")[ref]]\n",
        "  } and @comment(author: \"Alice\")[anchor] {\n",
        "    @p [Comment @link(\"https://comment.example\")[ref]]\n",
        "  }]\n",
        "  @textbox(width: 120pt, height: 40pt) {\n",
        "    @p [Box @link(\"https://box.example\")[box link]]\n",
        "  }\n",
        "  @table(columns: [2in]) {\n",
        "    @row { @cell [Cell @link(\"https://example.com/a?x=1&y=2\")[dedup]] }\n",
        "  }\n",
        "  @p [@bookmark(\"appendix\")[Appendix Section]]\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let doc_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(doc_xml.contains(
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
    ));
    assert!(doc_xml.contains("<w:hyperlink w:anchor=\"DslBookmark1\"><w:r><w:t xml:space=\"preserve\">See </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>appendix</w:t></w:r></w:hyperlink>"));

    // Main document deduplicates the three uses of https://example.com/a?x=1&y=2 into one relationship.
    let doc_rels = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert_eq!(
        doc_rels
            .matches("Target=\"https://example.com/a?x=1&amp;y=2\" TargetMode=\"External\"")
            .count(),
        1
    );
    assert!(doc_rels.contains("Target=\"mailto:team@example.com\" TargetMode=\"External\""));
    assert!(doc_rels.contains("Target=\"tel:+15550100\" TargetMode=\"External\""));
    assert!(doc_rels.contains("Target=\"https://box.example\" TargetMode=\"External\""));
    assert!(!doc_rels.contains("https://header.example"));
    assert!(!doc_rels.contains("https://note.example"));

    // Part-local external relationships live in each auxiliary story's own `.rels`.
    let header_xml = zip_entry_text(&first_bytes, "word/header1.xml")?;
    assert!(header_xml.contains(
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
    ));
    assert!(header_xml.contains("<w:hyperlink w:tooltip=\"Header docs\" r:id=\"rId1\">"));
    let header_rels = zip_entry_text(&first_bytes, "word/_rels/header1.xml.rels")?;
    assert!(header_rels.contains("Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"https://header.example/docs\" TargetMode=\"External\""));

    let footer_xml = zip_entry_text(&first_bytes, "word/footer1.xml")?;
    assert!(
        footer_xml
            .contains("<w:hyperlink w:tooltip=\"Jump to appendix\" w:anchor=\"DslBookmark1\">")
    );
    // Footer has only an internal bookmark link, so it needs no footer1.xml.rels or xmlns:r.
    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    assert!(archive.by_name("word/_rels/footer1.xml.rels").is_err());
    drop(archive);

    let footnotes_rels = zip_entry_text(&first_bytes, "word/_rels/footnotes.xml.rels")?;
    assert!(footnotes_rels.contains("Target=\"https://note.example\" TargetMode=\"External\""));
    let endnotes_rels = zip_entry_text(&first_bytes, "word/_rels/endnotes.xml.rels")?;
    assert!(endnotes_rels.contains("Target=\"https://endnote.example\" TargetMode=\"External\""));
    let comments_rels = zip_entry_text(&first_bytes, "word/_rels/comments.xml.rels")?;
    assert!(comments_rels.contains("Target=\"https://comment.example\" TargetMode=\"External\""));

    // No implicit word/styles.xml was fabricated for links.
    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    assert!(archive.by_name("word/styles.xml").is_err());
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
fn invalid_breaks_tabs_and_links_fail_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@page_break(extra: 1)\n",
            DiagnosticCode::UnsupportedBreakArgument,
        ),
        (
            "@column_break(1)\n",
            DiagnosticCode::UnsupportedBreakArgument,
        ),
        (
            "@p [@br(clear: .both)]\n",
            DiagnosticCode::InvalidBreakArgument,
        ),
        (
            "@p [@br(clear: .left, clear: .right)]\n",
            DiagnosticCode::DuplicateBreakArgument,
        ),
        (
            "@p [@br(extra: true)]\n",
            DiagnosticCode::UnsupportedBreakArgument,
        ),
        (
            "@p [@tab(width: 1in)]\n",
            DiagnosticCode::UnsupportedBreakArgument,
        ),
        (
            "@p [@link()[empty args]]\n",
            DiagnosticCode::MissingLinkArgument,
        ),
        (
            "@p [@link(\"https://a.example\", url: \"https://b.example\")[dup]]\n",
            DiagnosticCode::DuplicateLinkArgument,
        ),
        (
            "@p [@link(bookmark: \"a\", bookmark: \"b\")[dup]]\n",
            DiagnosticCode::DuplicateLinkArgument,
        ),
        (
            "@p [@link(url: \"https://a.example\", bookmark: \"a\")[both]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"javascript:alert(1)\")[xss]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"file:///etc/passwd\")[local]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"https://example.com/with space\")[space]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"https://\")[no host]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"relative/path\")[relative]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"https://example.com\", tooltip: \"\")[empty tooltip]]\n",
            DiagnosticCode::InvalidLinkArgument,
        ),
        (
            "@p [@link(\"https://example.com\", extra: 1)[unsupported]]\n",
            DiagnosticCode::UnsupportedLinkArgument,
        ),
        (
            "@p [@link(\"https://example.com\")[]]\n",
            DiagnosticCode::EmptyLink,
        ),
        (
            "@p [@link(\"https://a.example\")[outer @link(\"https://b.example\")[inner]]]\n",
            DiagnosticCode::NestedLink,
        ),
        (
            "@p [@link(bookmark: \"missing\")[broken]]\n",
            DiagnosticCode::UndefinedBookmark,
        ),
        (
            "@p [@ins(author: \"A\")[@link(\"https://example.com\")[not allowed]]]\n",
            DiagnosticCode::UnsupportedRevisionContent,
        ),
    ];

    for (source, expected_code) in cases {
        let sentinel = b"invalid break/link must not write".to_vec();
        let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid break/link source compiled: {source:?}"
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
        assert_eq!(failure.into_output().into_inner(), sentinel);
    }
    Ok(())
}

#[test]
fn breaks_and_links_expand_inside_control_flow_and_compose_with_spans_and_bookmarks()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params { split: bool = true }\n",
        "component divider() -> blocks {\n",
        "  @page_break()\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @p [@bookmark(\"top\")[@link(\"https://example.com\")[Visit @span(color: #0563C1, underline: .single)[home] (p. @word.page())]]]\n",
        "  @if params.split {\n",
        "    @divider()\n",
        "  }\n",
        "  @p [@link(bookmark: \"top\")[Back to top]]\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let repeated = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), repeated.bytes());

    let xml = first.main_document_xml();
    assert!(xml.contains(
        "<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/><w:hyperlink r:id=\"rId2\">"
    ));
    assert!(xml.contains("</w:hyperlink><w:bookmarkEnd w:id=\"0\"/>"));
    assert!(xml.contains("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"));
    assert!(xml.contains(
        "<w:hyperlink w:anchor=\"DslBookmark1\"><w:r><w:t>Back to top</w:t></w:r></w:hyperlink>"
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(first.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
