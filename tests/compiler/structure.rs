use super::*;
#[test]
fn heading_forms_emit_identical_deterministic_valid_packages() -> Result<(), Box<dyn Error>> {
    let compiler = Compiler::new();
    let markdown = compiler.build("# Same heading\n", Cursor::new(Vec::new()))?;
    assert_eq!(
        markdown.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
        ]
    );
    let markdown_bytes = markdown.into_output().into_inner();
    let repeated_bytes = compiler
        .build("# Same heading\n", Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let explicit_bytes = compiler
        .build(
            "@heading(level: 1) [Same heading]\n",
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let positional_bytes = compiler
        .build("@heading(1) [Same heading]\n", Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(markdown_bytes, repeated_bytes);
    assert_eq!(markdown_bytes, explicit_bytes);
    assert_eq!(markdown_bytes, positional_bytes);

    let document_xml = zip_entry_text(&markdown_bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:pStyle w:val=\"Heading1\"/>"));
    assert!(document_xml.contains("<w:outlineLvl w:val=\"0\"/>"));
    assert!(document_xml.contains("<w:keepNext/><w:keepLines/>"));

    let styles_xml = zip_entry_text(&markdown_bytes, "word/styles.xml")?;
    assert!(
        styles_xml.contains("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">")
    );
    assert!(styles_xml.contains("<w:style w:type=\"paragraph\" w:styleId=\"Heading1\">"));
    assert!(styles_xml.contains("<w:style w:type=\"paragraph\" w:styleId=\"Heading9\">"));
    assert!(styles_xml.contains("<w:basedOn w:val=\"Normal\"/>"));
    assert!(styles_xml.contains("<w:next w:val=\"Normal\"/>"));
    assert!(styles_xml.contains("<w:qFormat/>"));
    assert!(styles_xml.contains("<w:outlineLvl w:val=\"8\"/>"));

    let relationships_xml = zip_entry_text(&markdown_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships_xml.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\""
    ));
    assert!(relationships_xml.contains("Target=\"styles.xml\""));

    let content_types_xml = zip_entry_text(&markdown_bytes, "[Content_Types].xml")?;
    assert!(content_types_xml.contains(
        "PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\""
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(markdown_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn heading_inline_styles_and_level_nine_survive_to_word_xml() -> Result<(), Box<dyn Error>> {
    let compiled =
        CompiledDocx::compile("## 包含 **粗体** 和 *斜体*\n@heading(level: 9) [最深标题]\n")?;

    assert!(
        compiled
            .main_document_xml()
            .contains("<w:pStyle w:val=\"Heading2\"/>")
    );
    assert!(
        compiled
            .main_document_xml()
            .contains("<w:pStyle w:val=\"Heading9\"/>")
    );
    assert!(
        compiled
            .main_document_xml()
            .contains("<w:outlineLvl w:val=\"8\"/>")
    );
    assert_eq!(
        compiled.runs()?,
        [
            ObservedRun {
                text: "包含 ".to_owned(),
                bold: false,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "粗体".to_owned(),
                bold: true,
                italic: false,
                preserves_space: false,
            },
            ObservedRun {
                text: " 和 ".to_owned(),
                bold: false,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "斜体".to_owned(),
                bold: false,
                italic: true,
                preserves_space: false,
            },
            ObservedRun {
                text: "最深标题".to_owned(),
                bold: false,
                italic: false,
                preserves_space: false,
            },
        ]
    );
    Ok(())
}
#[test]
fn hash_boundaries_and_escape_remain_plain_prose_without_styles_part() -> Result<(), Box<dyn Error>>
{
    let compiled = CompiledDocx::compile("#not_heading\n\\# forced prose\n####### seven hashes\n")?;

    assert_eq!(
        compiled.paragraph_texts()?,
        ["#not_heading # forced prose ####### seven hashes"]
    );
    assert!(!compiled.main_document_xml().contains("<w:pPr>"));
    let mut archive = ZipArchive::new(Cursor::new(compiled.bytes()))?;
    assert!(archive.by_name("word/styles.xml").is_err());
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    Ok(())
}
#[test]
fn list_forms_emit_identical_deterministic_valid_packages() -> Result<(), Box<dyn Error>> {
    let markdown = concat!(
        "- first\n",
        "- **bold** and *italic*\n",
        "3. third\n",
        "1. fourth\n",
    );
    let explicit = concat!(
        "@list(.unordered) {\n",
        "  @item [first]\n",
        "  @item [**bold** and *italic*]\n",
        "}\n",
        "@list(kind: .ordered, start: 3) {\n",
        "  @item [third]\n",
        "  @item [fourth]\n",
        "}\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build(markdown, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/numbering.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(markdown, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let explicit_bytes = compiler
        .build(explicit, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);
    assert_eq!(first_bytes, explicit_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(document_xml.matches("<w:numPr>").count(), 4);
    assert_eq!(document_xml.matches("<w:numId w:val=\"1\"/>").count(), 2);
    assert_eq!(document_xml.matches("<w:numId w:val=\"2\"/>").count(), 2);
    assert!(
        document_xml.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>")
    );
    assert!(document_xml.contains("<w:rPr><w:b/></w:rPr><w:t>bold</w:t>"));
    assert!(document_xml.contains("<w:rPr><w:i/></w:rPr><w:t>italic</w:t>"));

    let numbering_xml = zip_entry_text(&first_bytes, "word/numbering.xml")?;
    let bullet = numbering_xml
        .find("<w:abstractNum w:abstractNumId=\"0\">")
        .expect("bullet abstract definition");
    let decimal = numbering_xml
        .find("<w:abstractNum w:abstractNumId=\"1\">")
        .expect("decimal abstract definition");
    let first_instance = numbering_xml
        .find("<w:num w:numId=\"1\">")
        .expect("first numbering instance");
    assert!(bullet < decimal && decimal < first_instance);
    assert!(numbering_xml[bullet..decimal].contains("<w:numFmt w:val=\"bullet\"/>"));
    assert!(numbering_xml[decimal..first_instance].contains("<w:numFmt w:val=\"decimal\"/>"));
    assert!(numbering_xml.contains(
        "<w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"3\"/></w:lvlOverride></w:num>"
    ));

    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships_xml.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\""
    ));
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types_xml.contains(
        "PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\""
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
fn independent_ordered_lists_use_distinct_numbering_instances() -> Result<(), Box<dyn Error>> {
    let compiled =
        CompiledDocx::compile("1. first\n1. second\n\n@p [break]\n\n1. third\n1. fourth\n")?;
    let document_xml = compiled.main_document_xml();
    assert_eq!(document_xml.matches("<w:numId w:val=\"1\"/>").count(), 2);
    assert_eq!(document_xml.matches("<w:numId w:val=\"2\"/>").count(), 2);

    let numbering_xml = zip_entry_text(compiled.bytes(), "word/numbering.xml")?;
    assert_eq!(numbering_xml.matches("<w:abstractNum ").count(), 1);
    assert_eq!(numbering_xml.matches("<w:num w:numId=").count(), 2);
    Ok(())
}
#[test]
fn incomplete_and_escaped_list_markers_emit_plain_prose_without_numbering()
-> Result<(), Box<dyn Error>> {
    let compiled = CompiledDocx::compile("-not a list\n1.not a list\n\\- forced prose\n")?;

    assert_eq!(
        compiled.paragraph_texts()?,
        ["-not a list 1.not a list - forced prose"]
    );
    assert!(!compiled.main_document_xml().contains("<w:numPr>"));
    let mut archive = ZipArchive::new(Cursor::new(compiled.bytes()))?;
    assert!(archive.by_name("word/numbering.xml").is_err());
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    Ok(())
}
#[test]
fn empty_and_invalid_lists_never_write_output() -> Result<(), Box<dyn Error>> {
    for source in ["- \n", "@list(.ordered) {\n  @item []\n}\n"] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("empty list item compiled successfully").into()),
        };
        assert_eq!(failure.diagnostics().len(), 1);
        assert_eq!(
            failure.diagnostics()[0].code(),
            DiagnosticCode::ExpectedSyntax
        );
        assert_eq!(
            failure.diagnostics()[0].message(),
            "expected inline content"
        );
        assert!(failure.into_output().into_inner().is_empty());
    }

    for (source, literal) in [
        ("0. zero\n", "0"),
        ("2147483648. overflow\n", "2147483648"),
        ("999999999999999999999. overflow\n", "999999999999999999999"),
        ("@list(.ordered, start: 0) {\n  @item [zero]\n}\n", "0"),
    ] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other("invalid list start compiled successfully").into());
            }
        };
        assert_eq!(failure.diagnostics().len(), 1);
        let diagnostic = &failure.diagnostics()[0];
        assert_eq!(diagnostic.code(), DiagnosticCode::InvalidListStart);
        assert_eq!(
            diagnostic.message(),
            format!("ordered list start must be from 1 through 2147483647, found `{literal}`")
        );
        let expected_start = source.find(literal).expect("source has list start") as u32;
        assert_eq!(
            (
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end()
            ),
            (
                expected_start,
                expected_start + u32::try_from(literal.len())?
            )
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}
#[test]
fn empty_and_invalid_headings_never_write_output() -> Result<(), Box<dyn Error>> {
    for source in ["# \n", "@heading(level: 1) []\n"] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("empty heading compiled successfully").into()),
        };
        assert_eq!(failure.diagnostics().len(), 1);
        assert_eq!(
            failure.diagnostics()[0].code(),
            DiagnosticCode::ExpectedSyntax
        );
        assert_eq!(
            failure.diagnostics()[0].message(),
            "expected inline content"
        );
        assert!(failure.into_output().into_inner().is_empty());
    }

    for (source, literal) in [
        ("@heading(level: 0) [zero]\n", "0"),
        ("@heading(level: 10) [ten]\n", "10"),
        ("@heading(level: 999999) [large]\n", "999999"),
    ] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other("invalid heading level compiled successfully").into());
            }
        };
        assert_eq!(failure.diagnostics().len(), 1);
        let diagnostic = &failure.diagnostics()[0];
        assert_eq!(diagnostic.code(), DiagnosticCode::InvalidHeadingLevel);
        assert_eq!(
            diagnostic.message(),
            format!("heading level must be from 1 through 9, found `{literal}`")
        );
        let expected_start = source.find(literal).expect("source has level") as u32;
        assert_eq!(
            (
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end()
            ),
            (
                expected_start,
                expected_start + u32::try_from(literal.len())?
            )
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}
