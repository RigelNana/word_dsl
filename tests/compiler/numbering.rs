use super::*;

#[test]
fn multilevel_markdown_and_explicit_lists_emit_deterministic_schema_valid_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "- Bullet L0\n",
        "  - Bullet L1\n",
        "    - Bullet L2\n",
        "      - Bullet L3\n",
        "- Bullet L0 second\n",
        "  1. Mixed ordered L1\n",
        "  2. Mixed ordered L1 second\n",
        "\n",
        "1. Ordered L0\n",
        "   1. Ordered L1\n",
        "      1. Ordered L2\n",
        "2. Ordered L0 second\n",
        "   1. Ordered L1 restarts\n",
        "\n",
        "@list(.ordered) {\n",
        "  @item {\n",
        "    Lead paragraph of item 1.\n",
        "\n",
        "    Continuation paragraph of item 1.\n",
        "\n",
        "    @list {\n",
        "      @item [Inherited level 1 inside block item]\n",
        "      @list(start: 3) {\n",
        "        @item [Inherited level 2 starting at 3]\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "  @item {\n",
        "    @table(columns: [1in, 1in]) {\n",
        "      @row { @cell [K] @cell [V] }\n",
        "    }\n",
        "  }\n",
        "  @item [Plain trailing item]\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, repeated);

    let document_xml = zip_entry_text(&first, "word/document.xml")?;
    let numbering_xml = zip_entry_text(&first, "word/numbering.xml")?;

    assert!(numbering_xml.contains("<w:multiLevelType w:val=\"multilevel\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"•\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"◦\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"2\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"▪\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:numFmt w:val=\"lowerLetter\"/><w:lvlText w:val=\"%2.\"/>"));
    assert!(numbering_xml.contains("<w:lvl w:ilvl=\"2\"><w:start w:val=\"1\"/><w:numFmt w:val=\"lowerRoman\"/><w:lvlText w:val=\"%3.\"/>"));
    assert!(
        numbering_xml
            .contains("<w:lvlOverride w:ilvl=\"2\"><w:startOverride w:val=\"3\"/></w:lvlOverride>")
    );

    // Markdown nested bullet levels 0..=3 share one numId.
    assert!(document_xml.contains("<w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>Bullet L0</w:t></w:r>"));
    assert!(document_xml.contains("<w:ilvl w:val=\"1\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>Bullet L1</w:t></w:r>"));
    assert!(document_xml.contains("<w:ilvl w:val=\"2\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>Bullet L2</w:t></w:r>"));
    assert!(document_xml.contains("<w:ilvl w:val=\"3\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>Bullet L3</w:t></w:r>"));
    // Mixed ordered child under bullet gets its own numId at ilvl 1.
    assert!(document_xml.contains("<w:ilvl w:val=\"1\"/><w:numId w:val=\"2\"/></w:numPr></w:pPr><w:r><w:t>Mixed ordered L1</w:t></w:r>"));
    // Continuation paragraph in `@item { ... }` is indented to level 0 start (720 twips).
    assert!(document_xml.contains(
        "<w:ind w:start=\"720\"/></w:pPr><w:r><w:t>Continuation paragraph of item 1.</w:t></w:r>"
    ));
    // Inherited level 1 inside block item shares parent numId (4); level 2 with start: 3 gets numId 5.
    assert!(document_xml.contains("<w:ilvl w:val=\"1\"/><w:numId w:val=\"4\"/></w:numPr></w:pPr><w:r><w:t>Inherited level 1 inside block item</w:t></w:r>"));
    assert!(document_xml.contains("<w:ilvl w:val=\"2\"/><w:numId w:val=\"5\"/></w:numPr></w:pPr><w:r><w:t>Inherited level 2 starting at 3</w:t></w:r>"));
    // Table-leading `@item { @table(...) }` emits an anchor numbered paragraph before `<w:tbl>`.
    assert!(
        document_xml.contains("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"4\"/></w:numPr></w:pPr><w:r><w:t></w:t></w:r></w:p><w:tbl>"),
        "actual document.xml:\n{document_xml}"
    );

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn named_numbering_formats_options_and_inline_shorthand_are_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "numbering chinese_outline {\n",
        "  levels: [\n",
        "    { format: .chinese_counting, text: \"第%1条\", suffix: .space, alignment: .left, indent: 24pt, hanging: 12pt },\n",
        "    { format: .chinese_counting_thousand, text: \"(%2)\", suffix: .nothing, alignment: .center, restart: false },\n",
        "    { format: .chinese_legal, text: \"%1.%3\", restart: 1, start: 2, alignment: .right },\n",
        "    { format: .ideograph_traditional, text: \"%4、\" },\n",
        "    { format: .ideograph_enclosed_circle, text: \"%5 \" },\n",
        "    { format: .decimal_zero, text: \"[%6]\" },\n",
        "    { format: .upper_roman, text: \"%7.\" },\n",
        "    { format: .upper_letter, text: \"%8)\" },\n",
        "    { format: .none, text: \"\" },\n",
        "  ]\n",
        "}\n",
        "---\n",
        "@list(numbering.chinese_outline) {\n",
        "  @item [第一条正文]\n",
        "  @list {\n",
        "    @item [二层条款]\n",
        "    @list {\n",
        "      @item [三层条款]\n",
        "    }\n",
        "  }\n",
        "}\n",
        "@list(numbering: numbering.chinese_outline, start: 5) {\n",
        "  @item [从第五条起]\n",
        "}\n",
        "@list(format: .lower_roman, text: \"(%1)\", start: 4) {\n",
        "  @item [Roman four]\n",
        "}\n",
        "@list(.unordered, format: .bullet, text: \"▸\") {\n",
        "  @item [Custom triangle bullet]\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, repeated);

    let numbering_xml = zip_entry_text(&first, "word/numbering.xml")?;
    for expected in [
        "<w:numFmt w:val=\"chineseCounting\"/>",
        "<w:suff w:val=\"space\"/>",
        "<w:lvlText w:val=\"第%1条\"/>",
        "<w:ind w:left=\"480\" w:hanging=\"240\"/>",
        "<w:numFmt w:val=\"chineseCountingThousand\"/>",
        "<w:lvlRestart w:val=\"0\"/>",
        "<w:suff w:val=\"nothing\"/>",
        "<w:lvlJc w:val=\"center\"/>",
        "<w:start w:val=\"2\"/>",
        "<w:numFmt w:val=\"chineseLegalSimplified\"/>",
        "<w:lvlRestart w:val=\"1\"/>",
        "<w:lvlJc w:val=\"right\"/>",
        "<w:numFmt w:val=\"ideographTraditional\"/>",
        "<w:numFmt w:val=\"ideographEnclosedCircle\"/>",
        "<w:numFmt w:val=\"decimalZero\"/>",
        "<w:numFmt w:val=\"upperRoman\"/>",
        "<w:numFmt w:val=\"upperLetter\"/>",
        "<w:numFmt w:val=\"none\"/>",
        "<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"5\"/></w:lvlOverride>",
        "<w:numFmt w:val=\"lowerRoman\"/><w:lvlText w:val=\"(%1)\"/>",
        "<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"4\"/></w:lvlOverride>",
        "<w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"▸\"/>",
    ] {
        assert!(
            numbering_xml.contains(expected),
            "expected `{expected}` in numbering.xml:\n{numbering_xml}"
        );
    }

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn list_continuation_shares_num_id_across_paragraphs_tables_and_sections()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@section {\n",
        "  @header {\n",
        "    @list(.ordered, id: \"steps\") {\n",
        "      @item [Header-scoped steps id does not collide with main story]\n",
        "    }\n",
        "  }\n",
        "  @list(.ordered, id: \"steps\", start: 2) {\n",
        "    @item [Step two]\n",
        "    @item [Step three]\n",
        "  }\n",
        "  Intervening prose paragraph.\n",
        "  @table(columns: [2in]) {\n",
        "    @row { @cell [Intervening table] }\n",
        "  }\n",
        "  @list(continue_from: \"steps\", id: \"steps_part2\") {\n",
        "    @item [Step four]\n",
        "    @list {\n",
        "      @item [Sub-step 4a]\n",
        "    }\n",
        "  }\n",
        "}\n",
        "@section {\n",
        "  @list(continue_from: \"steps_part2\") {\n",
        "    @item [Step five across section break]\n",
        "  }\n",
        "  @list(continue_from: \"steps\") {\n",
        "    @item [Step six continuing original id]\n",
        "  }\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, repeated);

    let document_xml = zip_entry_text(&first, "word/document.xml")?;
    let header_xml = zip_entry_text(&first, "word/header1.xml")?;
    let numbering_xml = zip_entry_text(&first, "word/numbering.xml")?;

    // Main story's `steps` is numId="1" (sections are lowered before headers/footers!).
    for text in [
        "Step two",
        "Step three",
        "Step four",
        "Step five across section break",
        "Step six continuing original id",
    ] {
        let needle = format!(
            "<w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r>"
        );
        assert!(
            document_xml.contains(&needle),
            "expected continued item `{text}` to share numId=1:\n{document_xml}"
        );
    }
    // Sub-step 4a is the final paragraph of Section 1, so `<w:sectPr>` follows `<w:numPr>`.
    assert!(
        document_xml.contains("<w:ilvl w:val=\"1\"/><w:numId w:val=\"1\"/></w:numPr><w:sectPr")
    );
    assert!(document_xml.contains("</w:sectPr></w:pPr><w:r><w:t>Sub-step 4a</w:t></w:r>"));
    // Header story's independent `steps` gets numId="2".
    assert!(header_xml.contains("<w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/>"));
    assert!(
        numbering_xml
            .contains("<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"2\"/></w:lvlOverride>")
    );

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn dynamic_control_flow_inside_lists_expands_items_and_sublists() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "enum Mode { full, brief }\n",
        "params {\n",
        "  mode: Mode = .full,\n",
        "  tasks: list<string> = [\"Design\", \"Verify\"],\n",
        "  include_empty_list: bool = false,\n",
        "}\n",
        "---\n",
        "@list(.ordered) {\n",
        "  @for task in params.tasks {\n",
        "    @item [Task: @{task}]\n",
        "    @if params.mode == Mode.full {\n",
        "      @list {\n",
        "        @item [Detail for @{task}]\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "  @match params.mode {\n",
        "    .full => { @item [Sign-off] },\n",
        "    .brief => {},\n",
        "  }\n",
        "}\n",
        "@list(.unordered) {\n",
        "  @if params.include_empty_list {\n",
        "    @item [Never shown]\n",
        "  }\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let full = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let document_xml = zip_entry_text(&full, "word/document.xml")?;
    assert!(document_xml.contains("Task: Design"));
    assert!(document_xml.contains("Detail for Design"));
    assert!(document_xml.contains("Task: Verify"));
    assert!(document_xml.contains("Detail for Verify"));
    assert!(document_xml.contains("Sign-off"));
    assert!(!document_xml.contains("Never shown"));
    // Only the non-empty ordered list allocates a num instance.
    let numbering_xml = zip_entry_text(&full, "word/numbering.xml")?;
    assert_eq!(numbering_xml.matches("<w:num ").count(), 1);

    // When all lists expand empty, word/numbering.xml is omitted on demand.
    let empty_only = concat!(
        "---\n",
        "params { show: bool = false }\n",
        "---\n",
        "Plain paragraph.\n",
        "@list(.ordered) {\n",
        "  @if params.show {\n",
        "    @item [Hidden]\n",
        "  }\n",
        "}\n",
    );
    let built_empty = compiler.build(empty_only, Cursor::new(Vec::new()))?;
    assert!(
        !built_empty
            .manifest()
            .entries()
            .iter()
            .any(|entry| entry == "word/numbering.xml")
    );

    let mut document = WordprocessingDocument::new(Cursor::new(full))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn heading_auto_numbering_binds_styles_and_numbering_on_demand() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "numbering doc_headings {\n",
        "  apply_to_headings: true,\n",
        "  levels: [\n",
        "    { format: .chinese_counting, text: \"第%1章\", suffix: .space },\n",
        "    { format: .decimal, text: \"%1.%2\", suffix: .space },\n",
        "    { format: .decimal, text: \"%1.%2.%3\", suffix: .space, indent: 18pt, hanging: 18pt },\n",
        "  ]\n",
        "}\n",
        "---\n",
        "# 总则\n",
        "## 适用范围\n",
        "### 例外条款\n",
        "正文段落。\n",
        "@list(numbering.doc_headings) {\n",
        "  @item [正文里复用同一方案不会抢占 Heading 样式]\n",
        "}\n",
    );

    let compiler = Compiler::new();
    let first = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first, repeated);

    let styles_xml = zip_entry_text(&first, "word/styles.xml")?;
    let numbering_xml = zip_entry_text(&first, "word/numbering.xml")?;

    // Body list gets abstractNumId=0 / numId=1; heading numbering gets abstractNumId=1 / numId=2.
    assert!(numbering_xml.contains("<w:pStyle w:val=\"Heading1\"/>"));
    assert!(numbering_xml.contains("<w:pStyle w:val=\"Heading2\"/>"));
    assert!(numbering_xml.contains("<w:pStyle w:val=\"Heading3\"/>"));
    assert!(!numbering_xml.contains("<w:pStyle w:val=\"Heading4\"/>"));
    // Level 0 heading has no explicit indent/hanging, so `<w:pPr>` is omitted on its `<w:lvl>`.
    assert!(numbering_xml.contains(
        "<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"chineseCounting\"/><w:pStyle w:val=\"Heading1\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"第%1章\"/><w:lvlJc w:val=\"left\"/></w:lvl>"
    ));
    // Level 2 heading HAS explicit indent/hanging, so `<w:pPr>` IS emitted.
    assert!(numbering_xml.contains(
        "<w:pStyle w:val=\"Heading3\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"%1.%2.%3\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:tabs><w:tab w:val=\"num\" w:pos=\"360\"/></w:tabs><w:ind w:left=\"360\" w:hanging=\"360\"/></w:pPr>"
    ));
    // `word/styles.xml` binds Heading1..Heading3 to numId="2" and leaves Heading4 unbound.
    assert!(styles_xml.contains(
        "w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/></w:numPr><w:outlineLvl w:val=\"0\"/></w:pPr>"
    ));
    assert!(styles_xml.contains(
        "w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:numPr><w:ilvl w:val=\"2\"/><w:numId w:val=\"2\"/></w:numPr><w:outlineLvl w:val=\"2\"/></w:pPr>"
    ));
    assert!(styles_xml.contains(
        "w:styleId=\"Heading4\"><w:name w:val=\"heading 4\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:outlineLvl w:val=\"3\"/></w:pPr>"
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );

    // On-demand check: declaring `apply_to_headings: true` without any headings emits neither styles.xml nor numbering.xml.
    let no_headings = concat!(
        "---\n",
        "numbering doc_headings {\n",
        "  apply_to_headings: true,\n",
        "  levels: [{ format: .decimal, text: \"%1.\" }]\n",
        "}\n",
        "---\n",
        "No headings here.\n",
    );
    let built_no_headings = compiler.build(no_headings, Cursor::new(Vec::new()))?;
    assert_eq!(
        built_no_headings.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    Ok(())
}

#[test]
fn invalid_numbering_and_lists_report_stable_diagnostics_without_writing() {
    let cases = [
        (
            "---\nnumbering a { levels: [{ format: .decimal }] }\nnumbering a { levels: [{ format: .bullet }] }\n---\nHi\n",
            DiagnosticCode::DuplicateNumbering,
        ),
        (
            "---\nnumbering a { levels: [{ format: .decimal }], levels: [{ format: .bullet }] }\n---\nHi\n",
            DiagnosticCode::DuplicateNumberingProperty,
        ),
        (
            "---\nnumbering a { apply_to_headings: true }\n---\nHi\n",
            DiagnosticCode::InvalidNumberingProperty,
        ),
        (
            "---\nnumbering a { levels: [] }\n---\nHi\n",
            DiagnosticCode::InvalidNumberingProperty,
        ),
        (
            "---\nnumbering a { levels: [{ format: .decimal, text: \"%2.\" }] }\n---\nHi\n",
            DiagnosticCode::InvalidNumberingProperty,
        ),
        (
            "---\nnumbering a { levels: [{ format: .bullet, start: 2 }] }\n---\nHi\n",
            DiagnosticCode::InvalidNumberingProperty,
        ),
        (
            "---\nnumbering a { levels: [{ format: .decimal, restart: 1 }] }\n---\nHi\n",
            DiagnosticCode::InvalidNumberingProperty,
        ),
        (
            "---\nnumbering a { levels: [{ format: .decimal }], unknown_prop: true }\n---\nHi\n",
            DiagnosticCode::UnsupportedNumberingProperty,
        ),
        (
            "---\nnumbering a { apply_to_headings: true, levels: [{ format: .decimal }] }\nnumbering b { apply_to_headings: true, levels: [{ format: .decimal }] }\n---\n# H\n",
            DiagnosticCode::DuplicateHeadingNumbering,
        ),
        (
            "@list(numbering.missing) { @item [A] }\n",
            DiagnosticCode::UnknownNumbering,
        ),
        (
            "@list(.ordered, kind: .unordered) { @item [A] }\n",
            DiagnosticCode::DuplicateListArgument,
        ),
        (
            "@list { @item [Top-level without kind] }\n",
            DiagnosticCode::InvalidListArgument,
        ),
        (
            "@list(.ordered, format: .bullet) { @item [Mismatch] }\n",
            DiagnosticCode::InvalidListArgument,
        ),
        (
            "@list(.ordered, id: \"a\") { @item [1] }\n@list(continue_from: \"a\", start: 5) { @item [2] }\n",
            DiagnosticCode::InvalidListArgument,
        ),
        (
            "@list(.ordered, extra: 1) { @item [A] }\n",
            DiagnosticCode::UnsupportedListArgument,
        ),
        (
            "@list(.ordered, id: \"dup\") { @item [1] }\n@list(.ordered, id: \"dup\") { @item [2] }\n",
            DiagnosticCode::DuplicateListId,
        ),
        (
            "@list(continue_from: \"missing\") { @item [1] }\n",
            DiagnosticCode::UnknownListId,
        ),
        (
            "---\nnumbering shallow { levels: [{ format: .decimal }] }\n---\n@list(numbering.shallow) {\n  @item [L0]\n  @list { @item [L1 exceeds 1 level] }\n}\n",
            DiagnosticCode::ListDepthExceeded,
        ),
        (
            "- 1\n  - 2\n    - 3\n      - 4\n        - 5\n          - 6\n            - 7\n              - 8\n                - 9\n                  - 10\n",
            DiagnosticCode::ListDepthExceeded,
        ),
        (
            "@list(format: .bullet, start: 3) { @item [Bullet start] }\n",
            DiagnosticCode::InvalidListStart,
        ),
        (
            "@list(.ordered) { @item {} }\n",
            DiagnosticCode::InvalidListArgument,
        ),
    ];

    let compiler = Compiler::new();
    for (source, expected) in cases {
        let mut output = Cursor::new(Vec::new());
        let error = compiler
            .build(source, &mut output)
            .expect_err(&format!("expected failure for source:\n{source}"));
        let diagnostics = error.diagnostics().expect("expected compile diagnostics");
        assert!(
            diagnostics.iter().any(|d| d.code() == expected),
            "expected {expected:?} for source:\n{source}\ngot: {diagnostics:#?}"
        );
        drop(error);
        assert!(
            output.into_inner().is_empty(),
            "failed build wrote output for source:\n{source}"
        );
    }
}
