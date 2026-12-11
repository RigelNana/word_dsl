use super::*;

#[test]
fn content_controls_and_data_stores_emit_deterministic_schema_valid_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = r#"---
data_store project {
  item_id: "{b0e1f2a3-4c5d-4e6f-8a9b-0c1d2e3f4a5b}"
  xml: "<project><customer>Acme</customer><row>R1</row></project>"
  schemas: ["http://example.com/project.xsd"]
}
data_store plain {
  item_id: "{11111111-2222-3333-4444-555555555555}"
  xml: "<notes/>"
}
data_store declared {
  item_id: "{22222222-3333-4444-5555-666666666666}"
  xml: "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><declared/>"
}
---
@p [Customer: @sdt.plain_text(multiline: true, alias: "Customer", tag: "customer", placeholder: "Type here", temporary: true, lock: .content, appearance: .tags, color: #FF0000, store: project, xpath: "/project/customer", prefix_mappings: "xmlns:p='http://example.com/project'")[Acme]]
@sdt.rich_text { @p [Rich body] }
@sdt.combo_box(items: ["Red", { display: "Green", value: "g" }], last_value: "g") { @p [Pick a color] }
@sdt.drop_down_list(items: ["A", "B"]) { @p [Pick one] }
@sdt.date(full_date: "2024-01-15T10:30:00Z", date_format: "yyyy-MM-dd", language: "en-US") { @p [Date field] }
@sdt.picture { @p [Picture field] }
@sdt.checkbox(checked: true, checked_symbol: "☒", checked_font: "Wingdings", unchecked_symbol: "☐", unchecked_font: "Wingdings") { @p [I agree] }
@sdt.group { @p [Grouped] }
@sdt.building_block(gallery: "Custom Gallery", category: "General", id: 7) { @p [Block field] }
@sdt.equation { @p [E = mc2] }
@sdt.citation { @p [Cite me] }
@sdt.bibliography { @p [Bibliography] }
@sdt.repeating_section(section_title: "Repeat this", allow_insert_delete: true) {
  @sdt.repeating_section_item { @p [Repeat item] }
}
@table(columns: [1in, 1in]) {
  @row(sdt: { kind: .plain_text, alias: "Row Control", store: project, xpath: "/project/row" }) {
    @cell(sdt: { kind: .plain_text, alias: "Cell Control" }) [cell text]
    @cell [plain cell]
  }
}
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "customXml/item1.xml",
            "customXml/_rels/item1.xml.rels",
            "customXml/itemProps1.xml",
            "customXml/item2.xml",
            "customXml/_rels/item2.xml.rels",
            "customXml/itemProps2.xml",
            "customXml/item3.xml",
            "customXml/_rels/item3.xml.rels",
            "customXml/itemProps3.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    // Story root declares MCE namespaces exactly once with both prefixes.
    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.starts_with(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
        "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" ",
        "xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" ",
        "xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" ",
        "mc:Ignorable=\"w14 w15\" w:conformance=\"transitional\">",
    )));
    assert_eq!(document_xml.matches("<w:sdt>").count(), 16);
    assert_eq!(document_xml.matches("<w:sdtPr>").count(), 16);
    assert_eq!(document_xml.matches("<w:sdtContent>").count(), 16);

    // Deterministic ids: 0x40000000 + source-order ordinal, explicit id preserved.
    assert!(document_xml.contains("<w:id w:val=\"1073741824\"/>"));
    assert!(document_xml.contains("<w:id w:val=\"1073741825\"/>"));
    assert!(document_xml.contains("<w:id w:val=\"1073741830\"/>"));
    assert!(document_xml.contains("<w:id w:val=\"7\"/>"));
    assert!(document_xml.contains("<w:id w:val=\"1073741838\"/>"));
    assert!(document_xml.contains("<w:id w:val=\"1073741839\"/>"));
    assert_eq!(document_xml.matches("<w:id w:val=\"10737418").count(), 15);

    // Inline control with the full basic-property set and a data binding.
    assert!(document_xml.contains(concat!(
        "<w:sdt><w:sdtPr>",
        "<w:alias w:val=\"Customer\"/>",
        "<w:tag w:val=\"customer\"/>",
        "<w:id w:val=\"1073741824\"/>",
        "<w:lock w:val=\"sdtContentLocked\"/>",
        "<w:placeholder><w:docPart w:val=\"Type here\"/></w:placeholder>",
        "<w:temporary/>",
        "<w:dataBinding w:storeItemID=\"{B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B}\" ",
        "w:xpath=\"/project/customer\" w:prefixMappings=\"xmlns:p=&apos;http://example.com/project&apos;\"/>",
        "<w15:color w:val=\"FF0000\"/>",
        "<w15:appearance w15:val=\"tags\"/>",
        "<w:text w:multiLine=\"1\"/>",
        "</w:sdtPr><w:sdtContent><w:r><w:t>Acme</w:t></w:r></w:sdtContent></w:sdt>",
    )));

    // Kind children per the local ooxmlsdk schema.
    assert!(document_xml.contains("<w:sdtPr><w:id w:val=\"1073741825\"/><w:richText/></w:sdtPr>"));
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"1073741826\"/>",
        "<w:comboBox w:lastValue=\"g\">",
        "<w:listItem w:value=\"Red\"/>",
        "<w:listItem w:displayText=\"Green\" w:value=\"g\"/>",
        "</w:comboBox></w:sdtPr>",
    )));
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"1073741827\"/>",
        "<w:dropDownList><w:listItem w:value=\"A\"/><w:listItem w:value=\"B\"/>",
        "</w:dropDownList></w:sdtPr>",
    )));
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"1073741828\"/>",
        "<w:date w:fullDate=\"2024-01-15T10:30:00Z\">",
        "<w:dateFormat w:val=\"yyyy-MM-dd\"/>",
        "<w:lid w:val=\"en-US\"/>",
        "</w:date></w:sdtPr>",
    )));
    assert!(document_xml.contains("<w:sdtPr><w:id w:val=\"1073741829\"/><w:picture/></w:sdtPr>"));
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"1073741830\"/><w14:checkbox>",
        "<w14:checked w14:val=\"1\"/>",
        "<w14:checkedState w14:font=\"Wingdings\" w14:val=\"2612\"/>",
        "<w14:uncheckedState w14:font=\"Wingdings\" w14:val=\"2610\"/>",
        "</w14:checkbox></w:sdtPr>",
    )));
    assert!(document_xml.contains("<w:sdtPr><w:id w:val=\"1073741831\"/><w:group/></w:sdtPr>"));
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"7\"/>",
        "<w:docPartObj><w:docPartGallery w:val=\"Custom Gallery\"/>",
        "<w:docPartCategory w:val=\"General\"/></w:docPartObj></w:sdtPr>",
    )));
    assert!(document_xml.contains("<w:sdtPr><w:id w:val=\"1073741833\"/><w:equation/></w:sdtPr>"));
    assert!(document_xml.contains("<w:sdtPr><w:id w:val=\"1073741834\"/><w:citation/></w:sdtPr>"));
    assert!(
        document_xml.contains("<w:sdtPr><w:id w:val=\"1073741835\"/><w:bibliography/></w:sdtPr>")
    );
    assert!(document_xml.contains(concat!(
        "<w:sdtPr><w:id w:val=\"1073741836\"/>",
        "<w15:repeatingSection><w15:sectionTitle w:val=\"Repeat this\"/>",
        "<w15:doNotAllowInsertDeleteSection w:val=\"0\"/>",
        "</w15:repeatingSection></w:sdtPr>",
    )));
    assert!(
        document_xml
            .contains("<w:sdtPr><w:id w:val=\"1073741837\"/><w15:repeatingSectionItem/></w:sdtPr>")
    );
    assert!(
        document_xml.contains("</w15:repeatingSection></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr>")
    );

    // Row-level control wraps the whole row; cell-level control wraps its cell.
    assert!(document_xml.contains(concat!(
        "<w:sdt><w:sdtPr><w:alias w:val=\"Row Control\"/>",
        "<w:id w:val=\"1073741838\"/>",
        "<w:dataBinding w:storeItemID=\"{B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B}\" ",
        "w:xpath=\"/project/row\"/>",
        "<w:text/></w:sdtPr><w:sdtContent><w:tr>",
    )));
    assert!(document_xml.contains(concat!(
        "<w:sdt><w:sdtPr><w:alias w:val=\"Cell Control\"/>",
        "<w:id w:val=\"1073741839\"/><w:text/></w:sdtPr>",
        "<w:sdtContent><w:tc>",
    )));
    assert!(document_xml.contains("</w:tc></w:sdtContent></w:sdt>"));
    assert!(document_xml.contains("</w:tr></w:sdtContent></w:sdt>"));
    assert!(document_xml.contains("<w:t>cell text</w:t>"));
    assert!(document_xml.contains("<w:t>plain cell</w:t>"));

    // Custom XML item parts carry the validated payload verbatim (not escaped).
    let item1 = zip_entry_text(&first_bytes, "customXml/item1.xml")?;
    assert_eq!(
        item1,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<project><customer>Acme</customer><row>R1</row></project>",
        )
    );
    let item2 = zip_entry_text(&first_bytes, "customXml/item2.xml")?;
    assert_eq!(
        item2,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<notes/>",
        )
    );
    // A payload that already declares UTF-8 is not given a duplicate declaration.
    let item3 = zip_entry_text(&first_bytes, "customXml/item3.xml")?;
    assert_eq!(
        item3,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><declared/>"
    );
    assert_eq!(item3.matches("<?xml ").count(), 1);

    // Item properties carry the canonical GUID and schema refs.
    let item_props_1 = zip_entry_text(&first_bytes, "customXml/itemProps1.xml")?;
    assert_eq!(
        item_props_1,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<ds:datastoreItem ds:itemID=\"{B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B}\" ",
            "xmlns:ds=\"http://schemas.openxmlformats.org/officeDocument/2006/customXml\">",
            "<ds:schemaRefs><ds:schemaRef ds:uri=\"http://example.com/project.xsd\"/>",
            "</ds:schemaRefs></ds:datastoreItem>",
        )
    );
    let item_props_2 = zip_entry_text(&first_bytes, "customXml/itemProps2.xml")?;
    assert_eq!(
        item_props_2,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<ds:datastoreItem ds:itemID=\"{11111111-2222-3333-4444-555555555555}\" ",
            "xmlns:ds=\"http://schemas.openxmlformats.org/officeDocument/2006/customXml\">",
            "</ds:datastoreItem>",
        )
    );
    let item_props_3 = zip_entry_text(&first_bytes, "customXml/itemProps3.xml")?;
    assert_eq!(
        item_props_3,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<ds:datastoreItem ds:itemID=\"{22222222-3333-4444-5555-666666666666}\" ",
            "xmlns:ds=\"http://schemas.openxmlformats.org/officeDocument/2006/customXml\">",
            "</ds:datastoreItem>",
        )
    );

    // Main-document customXml relationships and item->props relationships.
    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert_eq!(relationships.matches("<Relationship ").count(), 3);
    assert!(relationships.contains(concat!(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml\" ",
        "Target=\"../customXml/item1.xml\"",
    )));
    assert!(relationships.contains(concat!(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml\" ",
        "Target=\"../customXml/item2.xml\"",
    )));
    assert!(relationships.contains(concat!(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml\" ",
        "Target=\"../customXml/item3.xml\"",
    )));
    let item_relationships = zip_entry_text(&first_bytes, "customXml/_rels/item1.xml.rels")?;
    assert_eq!(item_relationships.matches("<Relationship ").count(), 1);
    assert!(item_relationships.contains(concat!(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps\" ",
        "Target=\"itemProps1.xml\"",
    )));

    // Content types use the Override form for both custom XML parts.
    let content_types = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types.contains(concat!(
        "PartName=\"/customXml/item1.xml\" ",
        "ContentType=\"application/xml\"",
    )));
    assert!(content_types.contains(concat!(
        "PartName=\"/customXml/itemProps1.xml\" ",
        "ContentType=\"application/vnd.openxmlformats-officedocument.customXmlProperties+xml\"",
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
fn content_controls_work_in_every_supported_story_with_story_local_mce()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@section {\n",
        "  @header {\n",
        "    @sdt.checkbox(checked: true, checked_symbol: \"☒\") { ",
        "@p [Header checkbox] }\n",
        "  }\n",
        "  @footer {\n",
        "    @p [Foot @sdt.checkbox(checked: false)[□]]\n",
        "  }\n",
        "  @p [Body @footnote {\n",
        "    @sdt.plain_text(appearance: .hidden) { @p [Note field] }\n",
        "  } @endnote {\n",
        "    @p [End @sdt.rich_text(appearance: .tags)[rich]]\n",
        "  } @comment(author: \"A\") [anchor] {\n",
        "    @sdt.picture(color: #00FF00) { @p [Comment picture] }\n",
        "  }]\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @sdt.checkbox(checked: false) { @p [Boxed checkbox] }\n",
        "  }\n",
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
            "word/footnotes.xml",
            "word/endnotes.xml",
            "word/comments.xml",
            "word/header1.xml",
            "word/footer1.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    // Main document: the textbox checkbox needs only w14.
    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains(concat!(
        "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" ",
        "xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" ",
        "mc:Ignorable=\"w14\"",
    )));
    assert!(!document_xml.contains("xmlns:w15="));
    assert_eq!(document_xml.matches("<w:sdt>").count(), 1);
    assert!(document_xml.contains("<w:txbxContent><w:sdt>"));

    // Header: block checkbox control declares its own w14.
    let header_xml = zip_entry_text(&first_bytes, "word/header1.xml")?;
    assert!(header_xml.starts_with(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
        "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" ",
        "xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" ",
        "mc:Ignorable=\"w14\">",
    )));
    assert_eq!(header_xml.matches("<w:sdt>").count(), 1);
    assert!(header_xml.contains("<w14:checked w14:val=\"1\"/>"));

    // Footer: inline checkbox control.
    let footer_xml = zip_entry_text(&first_bytes, "word/footer1.xml")?;
    assert!(footer_xml.contains("mc:Ignorable=\"w14\""));
    assert_eq!(footer_xml.matches("<w:sdt>").count(), 1);
    assert!(footer_xml.contains("<w14:checked w14:val=\"0\"/>"));

    // Footnote/endnote/comment stories carry w15 for appearance/color only.
    let footnotes_xml = zip_entry_text(&first_bytes, "word/footnotes.xml")?;
    assert!(footnotes_xml.starts_with(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
        "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" ",
        "xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" ",
        "mc:Ignorable=\"w15\">",
    )));
    assert!(!footnotes_xml.contains("xmlns:w14="));
    assert_eq!(footnotes_xml.matches("<w:sdt>").count(), 1);
    assert!(footnotes_xml.contains("<w15:appearance w15:val=\"hidden\"/>"));

    let endnotes_xml = zip_entry_text(&first_bytes, "word/endnotes.xml")?;
    assert!(endnotes_xml.contains("mc:Ignorable=\"w15\""));
    assert_eq!(endnotes_xml.matches("<w:sdt>").count(), 1);
    assert!(endnotes_xml.contains("<w15:appearance w15:val=\"tags\"/>"));

    let comments_xml = zip_entry_text(&first_bytes, "word/comments.xml")?;
    assert!(comments_xml.contains("mc:Ignorable=\"w15\""));
    assert_eq!(comments_xml.matches("<w:sdt>").count(), 1);
    assert!(comments_xml.contains("<w15:color w:val=\"00FF00\"/>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn packages_without_data_stores_add_no_custom_xml_parts_or_extension_namespaces()
-> Result<(), Box<dyn Error>> {
    let source = "@p [Plain]\n";
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let bytes = first.into_output().into_inner();
    let document_xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert!(!document_xml.contains("xmlns:mc="));
    assert!(!document_xml.contains("xmlns:w14="));
    assert!(!document_xml.contains("xmlns:w15="));
    assert!(!document_xml.contains("mc:Ignorable"));
    assert!(!document_xml.contains("<w:sdt"));
    assert!(!document_xml.contains("customXml"));
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
    assert!(archive.by_name("customXml/item1.xml").is_err());
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    drop(archive);
    Ok(())
}

#[test]
fn invalid_content_controls_and_data_stores_fail_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@sdt.bogus { @p [x] }\n",
            DiagnosticCode::InvalidContentControlKind,
        ),
        (
            concat!(
                "@sdt.plain_text(alias: \"a\", alias: \"b\") { ",
                "@p [x] }\n",
            ),
            DiagnosticCode::DuplicateContentControlProperty,
        ),
        (
            "@sdt.plain_text(color: \"red\") { @p [x] }\n",
            DiagnosticCode::InvalidContentControlProperty,
        ),
        (
            "@sdt.picture(multiline: true) { @p [x] }\n",
            DiagnosticCode::UnsupportedContentControlProperty,
        ),
        (
            "@sdt.rich_text(multiline: true) { @p [x] }\n",
            DiagnosticCode::UnsupportedContentControlProperty,
        ),
        (
            concat!("@sdt.building_block(section_title: \"t\") { ", "@p [x] }\n",),
            DiagnosticCode::UnsupportedContentControlProperty,
        ),
        (
            "@sdt.checkbox(checked_font: \"Wingdings\") { @p [x] }\n",
            DiagnosticCode::InvalidContentControlProperty,
        ),
        (
            concat!(
                "@sdt.plain_text(prefix_mappings: \"p='x'\") { ",
                "@p [x] }\n",
            ),
            DiagnosticCode::MissingDataStoreBinding,
        ),
        (
            "@table(columns: [1in]) { @row(sdt: {}) { @cell [x] } }\n",
            DiagnosticCode::MissingContentControlArgument,
        ),
        (
            concat!(
                "@sdt.plain_text(id: 9) { @p [a] }\n",
                "@sdt.plain_text(id: 9) { @p [b] }\n",
            ),
            DiagnosticCode::DuplicateContentControlId,
        ),
        (
            "@p [@sdt.repeating_section[x]]\n",
            DiagnosticCode::InvalidContentControlProperty,
        ),
        (
            "@table(columns: [1in]) { @row { @cell(sdt: { kind: .repeating_section }) [x] } }\n",
            DiagnosticCode::InvalidContentControlProperty,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<a/>\" }\n",
                "---\n",
                "@sdt.plain_text(store: ghost, xpath: \"/a\") { ",
                "@p [x] }\n",
            ),
            DiagnosticCode::UnknownDataStore,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<a/>\" }\n",
                "---\n",
                "@sdt.plain_text(store: s) { @p [x] }\n",
            ),
            DiagnosticCode::MissingDataStoreBinding,
        ),
        (
            "---\ndata_store x { xml: \"<a/>\" }\n---\n",
            DiagnosticCode::MissingDataStoreArgument,
        ),
        (
            concat!(
                "---\n",
                "data_store x { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "item_id: \"{22222222-3333-4444-5555-666666666666}\", xml: \"<a/>\" }\n",
                "---\n",
            ),
            DiagnosticCode::DuplicateDataStoreArgument,
        ),
        (
            "---\ndata_store x { item_id: \"nope\", xml: \"<a/>\" }\n---\n",
            DiagnosticCode::InvalidDataStoreArgument,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<a/>\" }\n",
                "data_store t { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<b/>\" }\n",
                "---\n",
            ),
            DiagnosticCode::DuplicateDataStoreItemId,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<!DOCTYPE a><a/>\" }\n",
                "---\n",
            ),
            DiagnosticCode::InvalidCustomXml,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<a/>\", extra: 1 }\n",
                "---\n",
            ),
            DiagnosticCode::UnsupportedDataStoreArgument,
        ),
        (
            concat!(
                "---\n",
                "data_store s { item_id: \"{11111111-2222-3333-4444-555555555555}\", ",
                "xml: \"<a/>\" }\n",
                "data_store s { item_id: \"{22222222-3333-4444-5555-666666666666}\", ",
                "xml: \"<b/>\" }\n",
                "---\n",
            ),
            DiagnosticCode::DuplicateDataStore,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid content control source compiled successfully: {source:?}"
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
