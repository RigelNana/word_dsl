use super::*;

#[test]
fn two_textboxes_emit_distinct_positions_z_order_and_deterministic_parts()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [Before]\n",
        "textbox(width: 100pt, height: 50pt, x: -10pt, y: 5pt, wrap: square, z_index: 2) {\n",
        "  paragraph [First box]\n",
        "}\n",
        "textbox(width: 2in, height: 72pt, x: 1cm, y: -2mm, wrap: none, z_index: 7, ",
        "name: \"Side note\") {\n",
        "  paragraph [Second box]\n",
        "}\n",
        "paragraph [After]\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml",]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(document_xml.matches("<wp:anchor ").count(), 2);
    assert_eq!(document_xml.matches("<wps:wsp>").count(), 2);
    assert_eq!(document_xml.matches("<wps:txbx>").count(), 2);
    assert_eq!(document_xml.matches("<w:txbxContent>").count(), 2);

    // Distinct deterministic docPr IDs shared by wp:docPr and wps:cNvPr.
    assert!(document_xml.contains("<wp:docPr id=\"1\" name=\"Text Box 1\"/>"));
    assert!(document_xml.contains("<wps:cNvPr id=\"1\" name=\"Text Box 1\"/>"));
    assert!(document_xml.contains("<wp:docPr id=\"2\" name=\"Side note\"/>"));
    assert!(document_xml.contains("<wps:cNvPr id=\"2\" name=\"Side note\"/>"));

    // Positions: 100pt wide at x=-10pt (=-127000 EMU), y=5pt (=63500 EMU).
    assert!(document_xml.contains(
        "<wp:positionH relativeFrom=\"column\"><wp:posOffset>-127000</wp:posOffset></wp:positionH>"
    ));
    assert!(document_xml.contains(
        "<wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>63500</wp:posOffset></wp:positionV>"
    ));
    // Second box: 2in x 1cm, y -2mm (-72000 EMU), default column/paragraph relative bases.
    assert!(document_xml.contains(
        "<wp:positionH relativeFrom=\"column\"><wp:posOffset>360000</wp:posOffset></wp:positionH>"
    ));
    assert!(document_xml.contains(
        "<wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>-72000</wp:posOffset></wp:positionV>"
    ));
    assert!(document_xml.contains("<wp:extent cx=\"1270000\" cy=\"635000\"/>"));
    assert!(document_xml.contains("<wp:extent cx=\"1828800\" cy=\"914400\"/>"));

    // Z-order from z_index is deterministic relativeHeight.
    assert!(document_xml.contains("relativeHeight=\"2\""));
    assert!(document_xml.contains("relativeHeight=\"7\""));
    assert!(document_xml.contains("behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\""));
    assert_eq!(document_xml.matches("allowOverlap=\"1\"").count(), 2);

    // Both wrap elements.
    assert_eq!(
        document_xml
            .matches("<wp:wrapSquare wrapText=\"bothSides\"/>")
            .count(),
        1
    );
    assert_eq!(document_xml.matches("<wp:wrapNone/>").count(), 1);

    // Default body insets are Word-compatible and always explicit.
    assert_eq!(
        document_xml
            .matches("<wps:bodyPr lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\"/>")
            .count(),
        2
    );

    // Namespaces are declared exactly when needed (no images: no xmlns:pic).
    assert!(document_xml.contains(
        "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\""
    ));
    assert!(
        document_xml.contains("xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"")
    );
    assert!(document_xml.contains(
        "xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\""
    ));
    assert!(!document_xml.contains("xmlns:pic="));
    assert!(!document_xml.contains("xmlns:r="));

    // Source order is preserved across the anchored paragraphs.
    let before = document_xml
        .find("<w:t>Before</w:t>")
        .expect("before paragraph");
    let first_box = document_xml
        .find("<w:t>First box</w:t>")
        .expect("first textbox content");
    let second_box = document_xml
        .find("<w:t>Second box</w:t>")
        .expect("second textbox content");
    let after = document_xml
        .find("<w:t>After</w:t>")
        .expect("after paragraph");
    assert!(before < first_box && first_box < second_box && second_box < after);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn every_wrap_family_maps_to_the_correct_anchor_wrap_element() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "textbox(width: 20pt, height: 10pt, wrap: none) { paragraph [none] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: square) { paragraph [square] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: tight) { paragraph [tight] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: through) { paragraph [through] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: top_and_bottom) { paragraph [top] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: behind_text) { paragraph [behind] }\n",
        "textbox(width: 20pt, height: 10pt, wrap: in_front_of_text) { paragraph [front] }\n",
    );
    let compiled = CompiledDocx::compile(source)?;
    let document_xml = compiled.main_document_xml();
    assert_eq!(document_xml.matches("<wp:anchor ").count(), 7);
    assert_eq!(document_xml.matches("<wp:wrapNone/>").count(), 3);
    assert_eq!(
        document_xml
            .matches("<wp:wrapSquare wrapText=\"bothSides\"/>")
            .count(),
        1
    );
    assert_eq!(document_xml.matches("<wp:wrapTopAndBottom/>").count(), 1);
    assert_eq!(
        document_xml
            .matches("<wp:wrapTight wrapText=\"bothSides\">")
            .count(),
        1
    );
    assert_eq!(
        document_xml
            .matches("<wp:wrapThrough wrapText=\"bothSides\">")
            .count(),
        1
    );

    // Tight and through both carry a deterministic rectangular wrap polygon:
    // start + one closing lineTo for each corner.
    assert_eq!(document_xml.matches("<wp:wrapPolygon>").count(), 2);
    assert_eq!(
        document_xml.matches("<wp:start x=\"0\" y=\"0\"/>").count(),
        2
    );
    assert_eq!(
        document_xml
            .matches("<wp:lineTo x=\"254000\" y=\"0\"/><wp:lineTo x=\"254000\" y=\"127000\"/><wp:lineTo x=\"0\" y=\"127000\"/><wp:lineTo x=\"0\" y=\"0\"/>")
            .count(),
        2
    );

    // behind_text and in_front_of_text both emit wrapNone, distinguished by behindDoc.
    let behind = document_xml
        .find("<w:t>behind</w:t>")
        .expect("behind textbox content");
    let behind_anchor = document_xml[..behind]
        .rfind("<wp:anchor ")
        .expect("behind anchor");
    assert!(document_xml[behind_anchor..behind].contains("behindDoc=\"1\""));
    let front = document_xml
        .find("<w:t>front</w:t>")
        .expect("front textbox content");
    let front_anchor = document_xml[..front]
        .rfind("<wp:anchor ")
        .expect("front anchor");
    assert!(document_xml[front_anchor..front].contains("behindDoc=\"0\""));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn internal_margins_wrap_margins_locks_and_visibility_survive_to_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "textbox(",
        "width: 50pt, height: 20pt,",
        "margins: (top: 1pt, right: 2pt, bottom: 3pt, left: 4pt),",
        "wrap_margins: (top: 5pt, right: 6pt),",
        "z_index: 9, allow_overlap: false,",
        "lock_anchor: true, lock_position: true, lock_size: true,",
        "visible: false, name: \"Locked\"",
        ") {\n",
        "  paragraph [hidden box]\n",
        "}\n",
        "textbox(width: 50pt, height: 20pt, margin: 0.5pt) {\n",
        "  paragraph [uniform]\n",
        "}\n",
    );
    let compiled = CompiledDocx::compile(source)?;
    let document_xml = compiled.main_document_xml();
    assert!(
        document_xml
            .contains("<wps:bodyPr lIns=\"50800\" tIns=\"12700\" rIns=\"25400\" bIns=\"38100\"/>")
    );
    assert!(
        document_xml
            .contains("<wps:bodyPr lIns=\"6350\" tIns=\"6350\" rIns=\"6350\" bIns=\"6350\"/>")
    );
    // wrap_margins with an omitted right/left default to zero, emitted as anchor attrs.
    assert!(document_xml.contains("distT=\"63500\" distB=\"0\" distL=\"0\" distR=\"76200\""));
    // anchor lock + shape locks.
    assert!(document_xml.contains("locked=\"1\""));
    assert!(document_xml.contains(
        "<wps:cNvSpPr txBox=\"1\"><a:spLocks noMove=\"1\" noResize=\"1\"/></wps:cNvSpPr>"
    ));
    assert!(document_xml.contains("relativeHeight=\"9\""));
    assert!(document_xml.contains("allowOverlap=\"0\""));
    // Hidden object: wp:anchor@hidden, wp:docPr@hidden, wps:cNvPr@hidden.
    assert_eq!(document_xml.matches(" hidden=\"1\"").count(), 3);
    assert_eq!(document_xml.matches("allowOverlap=\"1\"").count(), 1);

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn nested_rich_paragraphs_table_and_image_behave_like_ordinary_content()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "textbox(width: 150pt, height: 100pt, name: \"Rich\") {\n",
        "  paragraph [**bold** and *italic*]\n",
        "  table(\n",
        "    columns: [20mm, 20mm],\n",
        "    header: [\"A\", \"B\"],\n",
        "    rows: [[\"1\", \"2\"]],\n",
        "  )\n",
        "  image(source: \"logo.png\", size: (width: 10mm, height: 5mm), alt: \"Nested\")\n",
        "}\n",
        "paragraph [outside]\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build_with_assets(source, &TextboxAssets, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/media/image1.png",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build_with_assets(source, &TextboxAssets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let content_start = document_xml
        .find("<w:txbxContent>")
        .expect("textbox content opens");
    let content_end = document_xml
        .find("</w:txbxContent>")
        .expect("textbox content closes");
    let content = &document_xml[content_start..content_end];
    assert!(content.contains("<w:t>bold</w:t>"));
    assert!(content.contains("<w:rPr><w:b/></w:rPr>"));
    assert!(content.contains("<w:rPr><w:i/></w:rPr>"));
    assert!(content.contains("<w:tbl>"));
    assert!(content.contains("<w:drawing>"));

    // Nested images share the document relationship graph and the drawing id counter.
    assert!(document_xml.contains("r:embed=\"rId1\""));
    assert!(document_xml.contains("<wp:docPr id=\"1\" name=\"Rich\"/>"));
    assert!(document_xml.contains("<wp:docPr id=\"2\" name=\"Picture 2\" descr=\"Nested\"/>"));
    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships_xml.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\""
    ));
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(
        content_types_xml.contains("PartName=\"/word/media/image1.png\" ContentType=\"image/png\"")
    );

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn nested_fields_participate_in_field_update_traversal() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "textbox(width: 50pt, height: 30pt) {\n",
        "  word.toc(levels: 1..=2, include_page_numbers: true, hyperlinks: true)\n",
        "}\n",
    );
    let compiled = CompiledDocx::compile(source)?;
    assert!(compiled.main_document_xml().contains(
        "<w:instrText xml:space=\"preserve\"> TOC \\o &quot;1-2&quot; \\h \\z \\u </w:instrText>"
    ));
    let settings_xml = zip_entry_text(compiled.bytes(), "word/settings.xml")?;
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));
    Ok(())
}

#[test]
fn invalid_textbox_arguments_report_specific_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "textbox(width: 10pt) { paragraph [x] }\n",
            DiagnosticCode::MissingTextboxArgument,
        ),
        (
            "textbox(height: 10pt) { paragraph [x] }\n",
            DiagnosticCode::MissingTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt) {}\n",
            DiagnosticCode::EmptyTextboxBody,
        ),
        (
            "textbox(width: 10pt, height: 10pt) {}\n",
            DiagnosticCode::EmptyTextboxBody,
        ),
        (
            "textbox(width: 10pt, width: 20pt, height: 10pt) { paragraph [x] }\n",
            DiagnosticCode::DuplicateTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, margin: 1pt, margins: (top: 1pt, right: 1pt, bottom: 1pt, left: 1pt)) { paragraph [x] }\n",
            DiagnosticCode::DuplicateTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, borders: none) { paragraph [x] }\n",
            DiagnosticCode::UnsupportedTextboxArgument,
        ),
        (
            "textbox(width: 0pt, height: 10pt) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: -10pt, height: 10pt) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 4000000000pt, height: 10pt) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, z_index: -1) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, z_index: 4294967296) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, wrap: diagonal) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, horizontal_relative_to: line) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, visible: maybe) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, name: \"\") { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, margin: -1pt) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, margins: (top: 1pt, right: 1pt, bottom: 1pt)) { paragraph [x] }\n",
            DiagnosticCode::MissingTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, margins: (top: 1pt, top: 2pt, right: 1pt, bottom: 1pt, left: 1pt)) { paragraph [x] }\n",
            DiagnosticCode::DuplicateTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, margins: (middle: 1pt)) { paragraph [x] }\n",
            DiagnosticCode::UnsupportedTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, wrap_margins: (top: -1pt)) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt, wrap_margins: 1pt) { paragraph [x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "textbox(width: 10pt, height: 10pt) {\n  paragraph [outer]\n  textbox(width: 5pt, height: 5pt) { paragraph [inner] }\n}\n",
            DiagnosticCode::NestedTextbox,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid textbox compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code() == expected_code),
            "missing {expected_code:?} for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn textbox_body_accepts_headings_lists_and_explicit_paragraphs() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "textbox(width: 80pt, height: 60pt) {\n",
        "  ## Nested heading\n",
        "  - first\n",
        "  - second\n",
        "  paragraph(alignment: center) [centered]\n",
        "}\n",
    );
    let compiled = CompiledDocx::compile(source)?;
    let document_xml = compiled.main_document_xml();
    assert!(document_xml.contains("<w:pStyle w:val=\"Heading2\"/>"));
    assert!(document_xml.contains("<w:numPr>"));
    assert!(document_xml.contains("<w:jc w:val=\"center\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

struct TextboxAssets;
impl AssetStore for TextboxAssets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "logo.png" => Ok(TEST_PNG.to_vec()),
            _ => Err("test asset not found"),
        }
    }
}
