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

#[test]
fn header_footer_kinds_emit_deterministic_inheritable_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "section {\n",
        "  header(kind: default) { paragraph [Default header] }\n",
        "  header(kind: first) { paragraph [First {{ word.page_number() }}] }\n",
        "  header(kind: even) { paragraph [Even header] }\n",
        "  footer(kind: default) {\n",
        "    paragraph [Page {{ word.page_number() }} / {{ word.page_count() }}]\n",
        "  }\n",
        "  paragraph [First section]\n",
        "}\n",
        "section {\n",
        "  paragraph [Second section]\n",
        "}\n",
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
            "word/header1.xml",
            "word/header2.xml",
            "word/header3.xml",
            "word/footer1.xml",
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
        "<w:headerReference w:type=\"default\" r:id=\"rId2\"/>",
        "<w:headerReference w:type=\"first\" r:id=\"rId3\"/>",
        "<w:headerReference w:type=\"even\" r:id=\"rId4\"/>",
        "<w:footerReference w:type=\"default\" r:id=\"rId5\"/>",
    )));
    assert_eq!(document_xml.matches("<w:headerReference").count(), 3);
    assert_eq!(document_xml.matches("<w:footerReference").count(), 1);
    assert_eq!(document_xml.matches("<w:titlePg/>").count(), 2);

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\""
    ));
    assert!(relationships.contains(
        "Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\""
    ));
    assert!(relationships.contains(
        "Id=\"rId5\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\""
    ));

    let default_header = zip_entry_text(&first_bytes, "word/header1.xml")?;
    let first_header = zip_entry_text(&first_bytes, "word/header2.xml")?;
    let even_header = zip_entry_text(&first_bytes, "word/header3.xml")?;
    let footer = zip_entry_text(&first_bytes, "word/footer1.xml")?;
    assert!(default_header.contains("<w:t>Default header</w:t>"));
    assert!(first_header.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\">"));
    assert!(even_header.contains("<w:t>Even header</w:t>"));
    assert!(footer.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\">"));
    assert!(footer.contains("<w:fldSimple w:instr=\" NUMPAGES \" w:dirty=\"true\">"));

    let settings = zip_entry_text(&first_bytes, "word/settings.xml")?;
    assert!(settings.contains("<w:updateFields w:val=\"true\"/>"));
    assert!(settings.contains("<w:evenAndOddHeaders/>"));

    let content_types = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types.contains(
        "PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\""
    ));
    assert!(content_types.contains(
        "PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\""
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
fn header_story_supports_paragraph_table_and_image_with_part_local_relationships()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "section {\n",
        "  header(kind: default) {\n",
        "    paragraph [Header]\n",
        "    table(columns: [1in], rows: [[\"Cell\"]])\n",
        "    image(source: \"logo.png\", size: (width: 1in, height: 1in), alt: \"Pixel\")\n",
        "  }\n",
        "  paragraph [Body]\n",
        "}\n",
    );
    let compiled =
        Compiler::new().build_with_assets(source, &HeaderAssets, Cursor::new(Vec::new()))?;
    assert_eq!(
        compiled.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/header1.xml",
            "word/_rels/header1.xml.rels",
            "word/media/image1.png",
        ]
    );
    let bytes = compiled.into_output().into_inner();
    let header = zip_entry_text(&bytes, "word/header1.xml")?;
    assert!(header.contains("<w:t>Header</w:t>"));
    assert!(header.contains("<w:tbl>"));
    assert!(header.contains("<w:t>Cell</w:t>"));
    assert!(header.contains("<w:drawing>"));
    assert!(header.contains("descr=\"Pixel\""));
    assert!(header.contains("<a:blip r:embed=\"rId1\"/>"));

    let document_relationships = zip_entry_text(&bytes, "word/_rels/document.xml.rels")?;
    assert_eq!(
        document_relationships
            .matches("relationships/image")
            .count(),
        0
    );
    assert!(document_relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\""
    ));
    let header_relationships = zip_entry_text(&bytes, "word/_rels/header1.xml.rels")?;
    assert!(header_relationships.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\""
    ));

    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
    let mut image = Vec::new();
    archive
        .by_name("word/media/image1.png")?
        .read_to_end(&mut image)?;
    assert_eq!(image, TEST_PNG);
    drop(archive);

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_header_footer_shapes_report_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "header(kind: default) { paragraph [outside] }\n",
            DiagnosticCode::UnexpectedSyntax,
        ),
        (
            "section { header() { paragraph [missing] } }\n",
            DiagnosticCode::MissingHeaderFooterArgument,
        ),
        (
            "section { header(kind: odd) { paragraph [invalid] } }\n",
            DiagnosticCode::InvalidHeaderFooterArgument,
        ),
        (
            "section { header(kind: default, kind: first) { paragraph [duplicate] } }\n",
            DiagnosticCode::DuplicateHeaderFooterArgument,
        ),
        (
            concat!(
                "section {\n",
                "  header(kind: default) { paragraph [one] }\n",
                "  header(kind: default) { paragraph [two] }\n",
                "}\n",
            ),
            DiagnosticCode::DuplicateHeaderFooter,
        ),
        (
            "section { footer(kind: even) {} }\n",
            DiagnosticCode::EmptyHeaderFooter,
        ),
        (
            "section { footer(kind: default, link: previous) { paragraph [x] } }\n",
            DiagnosticCode::UnsupportedHeaderFooterArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let Err(BuildError::InvalidSource(failure)) = result else {
            return Err(io::Error::other(format!(
                "invalid header/footer compiled successfully: {source:?}"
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

struct HeaderAssets;

impl AssetStore for HeaderAssets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "logo.png" => Ok(TEST_PNG.to_vec()),
            _ => Err("test asset not found"),
        }
    }
}
#[test]
fn section_line_numbering_emits_deterministic_schema_valid_ln_num_type()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "section(\n",
        "  page: (size: a4, margin: 25mm),\n",
        "  columns: 2,\n",
        "  line_numbering: (count_by: 5, start: 10, restart: page, distance: 18pt),\n",
        ") {\n",
        "  paragraph [Numbered section]\n",
        "}\n",
        "section(line_numbering: ()) {\n",
        "  paragraph [Default numbering]\n",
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
    assert_eq!(xml.matches("<w:lnNumType").count(), 2);
    assert!(xml.contains(concat!(
        "<w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" ",
        "w:left=\"1417\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        "<w:lnNumType w:countBy=\"5\" w:start=\"10\" w:restart=\"newPage\" w:distance=\"360\"/>",
        "<w:cols w:num=\"2\"/>",
    )));
    assert!(xml.contains(
        "<w:sectPr><w:lnNumType w:countBy=\"1\" w:start=\"0\" w:restart=\"continuous\"/></w:sectPr>",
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
fn invalid_section_line_numbering_reports_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "section(line_numbering: 5) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (count_by: 0)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (count_by: 101)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (start: 32768)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (restart: weird)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (distance: -1pt)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(line_numbering: (count_by: 5, count_by: 5)) { paragraph [x] }\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        (
            "section(line_numbering: (bogus: 5)) { paragraph [x] }\n",
            DiagnosticCode::UnsupportedSectionArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid section line numbering compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure.diagnostics().len(),
            1,
            "unexpected diagnostics for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.diagnostics()[0].code(), expected_code);
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn page_and_column_records_emit_deterministic_schema_valid_section_properties()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "section(\n",
        "  page: (\n",
        "    size: a4,\n",
        "    orientation: landscape,\n",
        "    margin: (top: 20mm, right: 21mm, bottom: 22mm, left: 23mm),\n",
        "    header_distance: 12mm,\n",
        "    footer_distance: 13mm,\n",
        "    gutter: 5mm,\n",
        "    mirror_margins: false,\n",
        "  ),\n",
        "  columns: (count: 3, spacing: 12mm, separator: false),\n",
        ") { paragraph [Landscape preset] }\n",
        "section(\n",
        "  page: (\n",
        "    size: (width: 8in, height: 10in),\n",
        "    orientation: portrait,\n",
        "    margin: 25mm,\n",
        "    mirror_margins: true,\n",
        "  ),\n",
        "  columns: (count: 45, separator: true),\n",
        ") { paragraph [Custom portrait] }\n",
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
    assert!(xml.contains(concat!(
        "<w:type w:val=\"nextPage\"/>",
        "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>",
        "<w:pgMar w:top=\"1134\" w:right=\"1191\" w:bottom=\"1247\" ",
        "w:left=\"1304\" w:header=\"680\" w:footer=\"737\" w:gutter=\"283\"/>",
        "<w:mirrorMargins w:val=\"0\"/>",
        "<w:cols w:num=\"3\" w:space=\"680\" w:sep=\"0\"/>",
    )));
    assert!(xml.ends_with(concat!(
        "<w:p><w:r><w:t>Custom portrait</w:t></w:r></w:p>",
        "<w:sectPr>",
        "<w:pgSz w:w=\"11520\" w:h=\"14400\" w:orient=\"portrait\"/>",
        "<w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" ",
        "w:left=\"1417\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        "<w:mirrorMargins/>",
        "<w:cols w:num=\"45\" w:sep=\"1\"/>",
        "</w:sectPr></w:body></w:document>",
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
fn invalid_page_and_column_records_report_once_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "section(page: (size: b4, margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: -(size: a4, margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: -(width: 8in, height: 10in), margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: -(top: 1in, right: 1in, bottom: 1in, left: 1in))) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: -(count: 2, spacing: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: (width: 8in), margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: (width: 0in, height: 10in), margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: (width: 23in, height: 10in), margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, orientation: sideways, margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: (width: 8in, height: 10in), orientation: landscape, margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: -1pt)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: (top: 1in, right: 1in, bottom: 1in))) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: 1in, header_distance: -1pt)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: 1in, gutter: 23in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: 1in, mirror_margins: yes)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: 46) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: (spacing: 1in)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: (count: 2, spacing: -1pt)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: (count: 2, separator: yes)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(columns: (count: 2, separator: -true)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: 1in, mirror_margins: -false)) { paragraph [x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "section(page: (size: a4, size: a5, margin: 1in)) { paragraph [x] }\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        (
            "section(columns: (count: 2, count: 3)) { paragraph [x] }\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        (
            "section(page: (size: a4, margin: 1in, paper: a4)) { paragraph [x] }\n",
            DiagnosticCode::UnsupportedSectionArgument,
        ),
        (
            "section(columns: (count: 2, equal_width: true)) { paragraph [x] }\n",
            DiagnosticCode::UnsupportedSectionArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid page/columns input compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure.diagnostics().len(),
            1,
            "unexpected diagnostics for {source:?}: {:#?}",
            failure.diagnostics()
        );
        assert_eq!(failure.diagnostics()[0].code(), expected_code);
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn preset_page_sizes_map_to_canonical_schema_valid_twips() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("a3", 16_838, 23_811),
        ("a4", 11_906, 16_838),
        ("a5", 8_391, 11_906),
        ("letter", 12_240, 15_840),
        ("legal", 12_240, 20_160),
        ("tabloid", 15_840, 24_480),
    ];
    for (preset, width, height) in cases {
        let source = format!("section(page: (size: {preset}, margin: 1in)) {{ paragraph [x] }}\n");
        let bytes = Compiler::new()
            .build(&source, Cursor::new(Vec::new()))?
            .into_output()
            .into_inner();
        let xml = zip_entry_text(&bytes, "word/document.xml")?;
        assert!(
            xml.contains(&format!("<w:pgSz w:w=\"{width}\" w:h=\"{height}\"/>")),
            "unexpected page size for {preset}: {xml}"
        );
        let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
        let validation_errors = document.validate()?;
        assert!(
            validation_errors.is_empty(),
            "OOXML validation errors for {preset}: {validation_errors:#?}"
        );
    }
    Ok(())
}
