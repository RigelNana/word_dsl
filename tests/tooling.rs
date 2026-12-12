use std::error::Error;
use std::io::Cursor;

use serde_json::Value;
use word_dsl::{
    Compiler, DIAGNOSTIC_JSON_SCHEMA_VERSION, DiagnosticReport, Formatter, SourceFile,
    Utf16Position,
};

#[test]
fn utf16_positions_handle_ascii_cjk_emoji_and_crlf() {
    let text = "a中😀b\r\n第二行\n";
    let file = SourceFile::new(text).expect("small test source fits in u32");

    // Line 0: 'a' (0..1, u16 0), '中' (1..4, u16 1), '😀' (4..8, u16 2..4), 'b' (8..9, u16 4)
    assert_eq!(file.utf16_position(0), Some(Utf16Position::new(0, 0)));
    assert_eq!(file.utf16_position(1), Some(Utf16Position::new(0, 1)));
    assert_eq!(file.utf16_position(4), Some(Utf16Position::new(0, 2)));
    assert_eq!(file.utf16_position(8), Some(Utf16Position::new(0, 4)));
    assert_eq!(file.utf16_position(9), Some(Utf16Position::new(0, 5)));

    // Line 1 starts after "\r\n" at byte 11: '第' (11..14, u16 0), '二' (14..17, u16 1), '行' (17..20, u16 2)
    assert_eq!(file.utf16_position(11), Some(Utf16Position::new(1, 0)));
    assert_eq!(file.utf16_position(14), Some(Utf16Position::new(1, 1)));
    assert_eq!(file.utf16_position(17), Some(Utf16Position::new(1, 2)));
    assert_eq!(file.utf16_position(20), Some(Utf16Position::new(1, 3)));

    // Reverse mapping round-trips cleanly (including clamping inside surrogate pair and past EOL)
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 0)), 0);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 1)), 1);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 2)), 4);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 4)), 8);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 5)), 9);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(0, 99)), 9);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(1, 0)), 11);
    assert_eq!(file.byte_offset_from_utf16(Utf16Position::new(1, 2)), 17);
    assert_eq!(
        file.byte_offset_from_utf16(Utf16Position::new(99, 0)),
        text.len() as u32
    );
}

#[test]
fn diagnostic_json_report_emits_stable_schema_with_utf16_spans() -> Result<(), Box<dyn Error>> {
    let source = "🚀中 @p(style: styles.missing)[Hi]\n";
    let diagnostics = Compiler::new()
        .check(source)
        .expect_err("unknown style must fail check");
    let report = DiagnosticReport::new(Some("demo.wdsl"), source, &diagnostics);
    let json_text = report.to_json();
    let parsed: Value = serde_json::from_str(&json_text)?;

    assert_eq!(
        parsed["schema_version"].as_u64(),
        Some(u64::from(DIAGNOSTIC_JSON_SCHEMA_VERSION))
    );
    assert_eq!(parsed["ok"].as_bool(), Some(false));
    assert_eq!(parsed["file"].as_str(), Some("demo.wdsl"));
    let items = parsed["diagnostics"]
        .as_array()
        .expect("diagnostics array must exist");
    assert!(!items.is_empty());

    let first = &items[0];
    assert_eq!(first["severity"].as_str(), Some("error"));
    assert!(first["code"].as_str().is_some_and(|c| c.starts_with("WD")));
    assert!(first["message"].as_str().is_some_and(|m| !m.is_empty()));
    assert_eq!(first["span"]["start_line"].as_u64(), Some(1));
    assert_eq!(first["span"]["start_utf16"]["line"].as_u64(), Some(0));
    assert!(
        first["span"]["start_utf16"]["character"]
            .as_u64()
            .is_some_and(|ch| ch > 0)
    );
    Ok(())
}

#[test]
fn formatter_is_idempotent_and_preserves_docx_bytes_verbatim() -> Result<(), Box<dyn Error>> {
    let messy = concat!(
        "---\n",
        "// Document metadata\n",
        "metadata{title:\"Formatter Test\",author:[\"Antigravity\"],language:\"zh-CN\"}\n",
        "// Theme config\n",
        "theme{primary:#1F4E79,fonts:{major:\"Calibri\",minor:\"Calibri\"}}\n",
        "// Lead style comment stays attached\n",
        "style   lead : paragraph {  font:{bold:true}\n",
        "spacing:{after:6pt}\n",
        "color:theme.primary }\n",
        "style code : character { font:{family:\"Consolas\",size:9.5pt} }\n",
        "numbering legal {\n",
        "apply_to_headings:false\n",
        "levels:[{format:.decimal,text:\"%1.\",indent:7mm,hanging:7mm},{format:.lower_letter,text:\"%2)\",indent:14mm,hanging:7mm}]\n",
        "}\n",
        "enum  Status{Draft,Approved}\n",
        "let   state = Status.Approved\n",
        "fn  label( s : Status ) -> string = match s { Status.Draft => \"草稿\", Status.Approved => \"已通过\" }\n",
        "component  callout(msg:string)->blocks{@p(style:styles.lead)[@msg]}\n",
        "---\n",
        "#   格式化与等价性测试\n",
        "\n\n\n",
        "第一段保留原始换行，包含 @span(style: styles.code)[exact  spaces] 与 @bookmark(\"sec1\")[书签锚点]。\n",
        "第二行紧跟在第一段内，绝不自动折行，并链接到 @link(bookmark: \"sec1\")[第一节] 和 @link(url: \"https://example.com\")[外链]。\n",
        "\\# 转义井号保持普通段落。\n",
        "\n",
        "// 列表注释\n",
        "-   一级条目 A\n",
        "    - 二级条目 A1\n",
        "        1. 三级有序 1\n",
        "        2. 三级有序 2\n",
        "- 一级条目 B\n",
        "\n",
        "@list(numbering:numbering.legal,id:\"steps\"){\n",
        "@item[第一步 @br 第二行 @tab 对齐]\n",
        "@item{\n",
        "@p(style:styles.lead)[多块条目第一段]\n",
        "@list(numbering:numbering.legal){@item[嵌套子项]}\n",
        "}\n",
        "}\n",
        "\n",
        "@callout(msg: label(state))\n",
        "\n",
        "@table(columns:[4cm,6cm]){\n",
        "@thead{@cell[项目]@cell[状态]}\n",
        "@row{@cell[格式化]@cell[状态：@{label(state)}]}\n",
        "}\n",
        "\n",
        "@page_break\n",
        "@p[末页参见第 @word.page_ref(\"sec1\") 页]\n",
    );

    let formatter = Formatter::new();
    let formatted_once = formatter.format(messy);
    let formatted_twice = formatter.format(&formatted_once);

    // 1. Strict idempotence: F(F(x)) == F(x)
    assert_eq!(formatted_once, formatted_twice);
    assert!(formatter.check(&formatted_once));

    // 2. Comments stay attached (no blank line inserted between comment and style)
    assert!(
        formatted_once.contains("// Lead style comment stays attached\nstyle lead: paragraph {")
    );
    // 3. Multiple blank lines collapsed to single blank line
    assert!(!formatted_once.contains("\n\n\n"));
    // 4. Inline spaces and escaped prose preserved verbatim
    assert!(formatted_once.contains("@span(style: styles.code)[exact  spaces]"));
    assert!(formatted_once.contains("\\# 转义井号保持普通段落。"));
    // 5. Markdown nested list indentation canonicalized to 2-space steps
    assert!(formatted_once.contains(
        "- 一级条目 A\n  - 二级条目 A1\n    1. 三级有序 1\n    2. 三级有序 2\n- 一级条目 B"
    ));

    // 6. Byte-for-byte identical DOCX output before and after formatting!
    let raw_docx = Compiler::new()
        .build(messy, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let formatted_docx = Compiler::new()
        .build(&formatted_once, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(
        raw_docx, formatted_docx,
        "formatting must not alter compiled DOCX bytes"
    );
    Ok(())
}

#[test]
fn formatter_preserves_malformed_regions_without_losing_user_text() {
    let broken = concat!(
        "---\n",
        "style  good : paragraph { bold:true }\n",
        "---\n",
        "# Valid Heading\n",
        "\n",
        "@table(cols: [3cm, ) {\n",
        "  @row { @cell [broken\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(broken);
    let twice = formatter.format(&once);

    assert_eq!(once, twice);
    assert!(once.contains("style good: paragraph {\n  bold: true\n}"));
    assert!(once.contains("@table(cols: [3cm, ) {"));
    assert!(once.contains("@cell [broken"));
}

#[test]
fn formatter_edge_cases_are_all_idempotent() {
    let cases = [
        "",
        "// standalone comment only\n",
        "---\nlet a = 1 + 2 * 3\nlet b = [x * 2 for x in 1..=5 if x > 2]\n---\n",
        concat!(
            "@document {\n",
            "  @section(page: { size: .a4, orientation: .portrait, margin: { top: 20mm, right: 20mm, bottom: 20mm, left: 20mm } }) {\n",
            "    @header(kind: .default) { @p[Header @word.page() / @word.pages()] }\n",
            "    @footer(kind: .default) { @p[Footer] }\n",
            "    @word.toc(levels: 1..=3, hyperlinks: true)\n",
            "    @if true {\n",
            "      @p[yes]\n",
            "    } @else {\n",
            "      @p[no]\n",
            "    }\n",
            "    @for i in 1..=3 {\n",
            "      @p[Item @i]\n",
            "    }\n",
            "    @match .a {\n",
            "      // match comment\n",
            "      .a => { @p[A] }\n",
            "      _ => { @p[Other] }\n",
            "    }\n",
            "    @sdt.rich_text(tag: \"summary\", title: \"Summary\") { @p[SDT body] }\n",
            "    @textbox(width: 6cm, height: 3cm) { @p[Box] }\n",
            "    @image(source: \"fig.png\", size: { width: 8cm }, alt: \"Fig\", alignment: .center, keep_with_next: true)\n",
            "    Inline @image(source: \"icon.png\", size: { height: 10pt }, alt: \"Icon\") text.\n",
            "    @column_break\n",
            "  }\n",
            "}\n",
        ),
    ];

    let formatter = Formatter::new();
    for (idx, input) in cases.into_iter().enumerate() {
        let once = formatter.format(input);
        let twice = formatter.format(&once);
        assert_eq!(once, twice, "case {idx} was not idempotent");
        assert!(formatter.check(&once), "case {idx} failed Formatter::check");
    }
}

#[test]
fn formatter_preserves_builtin_styles_section_layout_style_ref_and_inline_images()
-> Result<(), Box<dyn Error>> {
    let messy = concat!(
        "---\n",
        "style   word.styles.normal : paragraph { font:{size:12pt}\nspacing:{before:0pt,after:0pt} }\n",
        "style word.styles.heading1:paragraph{alignment:.center\npage_break_before:true}\n",
        "---\n",
        "@document{\n",
        "@section(break_type:.odd_page,page_numbering:{format:.upper_roman,start:1}){\n",
        "@header{}\n",
        "@footer{@p[@word.style_ref(word.styles.heading1, number: true) - @word.page()]}\n",
        "# 第一章\n",
        "@p(indentation:{first_line:0pt})[正文]\n",
        "}\n",
        "}\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(messy);
    let twice = formatter.format(&once);
    assert_eq!(once, twice);
    assert!(formatter.check(&once));
    assert!(once.contains("style word.styles.normal: paragraph {"));
    assert!(once.contains("style word.styles.heading1: paragraph {"));
    assert!(once.contains("@header {}"));
    assert!(once.contains("@word.style_ref(word.styles.heading1, number: true)"));

    let raw_docx = Compiler::new()
        .build(messy, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let formatted_docx = Compiler::new()
        .build(&once, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, formatted_docx);
    Ok(())
}

#[test]
fn formatter_preserves_v030_settings_doc_grid_fit_width_and_textbox_visuals()
-> Result<(), Box<dyn Error>> {
    let messy = concat!(
        "---\n",
        "settings{punctuation_compression:.compress\neast_asia_layout:true\ndefault_tab_stop:21pt}\n",
        "---\n",
        "@document{\n",
        "@section(doc_grid:{type:.lines,line_pitch:15.6pt}){\n",
        "@p(spacing:{before_lines:1.0,after_lines:0.5})[@span(fit_width:48pt)[日期]@symbol(font:\"Wingdings 2\",char:\"F052\")]\n",
        "@textbox(width:15.65mm,height:237.5mm,text_direction:.vertical_rotated,vertical_alignment:.top,fill:#FFFFFF,border:{width:0.75pt,color:#000000}){@p[书脊]}\n",
        "}\n",
        "}\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(messy);
    let twice = formatter.format(&once);
    assert_eq!(once, twice);
    assert!(formatter.check(&once));
    assert!(once.contains("settings {\n  punctuation_compression: .compress\n"));

    let raw_docx = Compiler::new()
        .build(messy, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let formatted_docx = Compiler::new()
        .build(&once, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, formatted_docx);
    Ok(())
}

#[test]
fn formatter_preserves_v031_math_blocks_inline_math_and_math_settings() -> Result<(), Box<dyn Error>>
{
    let messy = concat!(
        "---\n",
        "settings{math:{font:\"Cambria Math\",small_frac:false,nary_limits:.under_over}}\n",
        "---\n",
        "@document{\n",
        "@p[行内公式 $I \\in \\mathbb{R}^{H \\times W}$ 与 @math[M_f = \\max(M_1, M_2)]]\n",
        "@math(number:\"(2-1)\",label:\"eq_1\"){D_v = \\frac{1}{|M|} \\sum_{i \\in M} |V(i)|}\n",
        "$$\nE = mc^2\n$$\n",
        "}\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(messy);
    let twice = formatter.format(&once);
    assert_eq!(once, twice);
    assert!(formatter.check(&once));
    assert!(once.contains(
        "@math(number: \"(2-1)\", label: \"eq_1\") {D_v = \\frac{1}{|M|} \\sum_{i \\in M} |V(i)|}"
    ));
    assert!(once.contains("$$\nE = mc^2\n$$"));

    let raw_docx = Compiler::new()
        .build(messy, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let formatted_docx = Compiler::new()
        .build(&once, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, formatted_docx);
    Ok(())
}

#[test]
fn formatter_preserves_v032_modules_presets_includes_and_children() -> Result<(), Box<dyn Error>> {
    let template = concat!(
        "---\n",
        "preset   thesis_page : page {\n",
        "size:.a4\n",
        "margin:{top:25mm,bottom:25mm,left:25mm,right:25mm}\n",
        "}\n",
        "preset thesis_grid : doc_grid { type:.lines, line_pitch:15.6pt }\n",
        "enum  Mode{draft,final}\n",
        "component  section_box(title:string)->blocks{\n",
        "@section(page:presets.thesis_page,doc_grid:presets.thesis_grid){\n",
        "# @title\n",
        "@children\n",
        "}\n",
        "}\n",
        "---\n",
    );
    let main = concat!(
        "---\n",
        "import   \"templates/t.wdsl\"   as   heu\n",
        "params { mode : heu.Mode = heu.Mode.draft }\n",
        "---\n",
        "@document {\n",
        "@heu.section_box(\"第一章\") {\n",
        "@include(\"chapters/ch1.wdsl\")\n",
        "@include \"chapters/ch2.wdsl\"\n",
        "}\n",
        "}\n",
    );

    let formatter = Formatter::new();
    for raw in [template, main] {
        let once = formatter.format(raw);
        let twice = formatter.format(&once);
        assert_eq!(once, twice, "v0.32 formatting must be idempotent:\n{once}");
        assert!(formatter.check(&once));
    }

    let formatted_template = formatter.format(template);
    assert!(formatted_template.contains("preset thesis_page: page {"));
    assert!(formatted_template.contains("@children"));

    let formatted_main = formatter.format(main);
    assert!(formatted_main.contains("import \"templates/t.wdsl\" as heu"));
    assert!(formatted_main.contains("mode: heu.Mode = heu.Mode.draft"));
    assert!(formatted_main.contains("@heu.section_box(\"第一章\") {"));
    assert!(formatted_main.contains("@include(\"chapters/ch1.wdsl\")"));
    assert!(formatted_main.contains("@include \"chapters/ch2.wdsl\""));

    let loader_raw = word_dsl::InMemoryModuleLoader::new()
        .with_file("templates/t.wdsl", template)
        .with_file("chapters/ch1.wdsl", "@p[第一节]\n")
        .with_file("chapters/ch2.wdsl", "@p[第二节]\n");
    let loader_fmt = word_dsl::InMemoryModuleLoader::new()
        .with_file("templates/t.wdsl", &formatted_template)
        .with_file("chapters/ch1.wdsl", "@p[第一节]\n")
        .with_file("chapters/ch2.wdsl", "@p[第二节]\n");
    let assets = word_dsl::FileSystemAssetStore::new(std::env::temp_dir())?;
    let inputs = word_dsl::InputValues::new();
    let raw_docx = Compiler::new()
        .build_with_modules(
            main,
            Some("main.wdsl"),
            &inputs,
            &assets,
            &loader_raw,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let fmt_docx = Compiler::new()
        .build_with_modules(
            &formatted_main,
            Some("main.wdsl"),
            &inputs,
            &assets,
            &loader_fmt,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, fmt_docx);
    Ok(())
}

#[test]
fn formatter_handles_v033_bibliography_captions_and_list_of_idempotently()
-> Result<(), Box<dyn Error>> {
    let messy = concat!(
        "---\n",
        "bibliography{sources:[\"refs.bib\"],style:.gb_t_7714,sort:.citation_order,superscript:true,compress:true,links:true,numbering:.native_list}\n",
        "settings{\n",
        "captions:{figure:{prefix:\"图 \",chapter_level:1,chapter_separator:\".\",separator:\"  \"},table:{prefix:\"表 \",chapter_level:1},equation:{prefix:\"(\",suffix:\")\",chapter_level:1,chapter_separator:\"-\"}}\n",
        "}\n",
        "---\n",
        "@word.tof()\n",
        "@word.tot()\n",
        "@word.list_of(\"Listing\")\n",
        "\n",
        "# 第一章\n",
        "\n",
        "正文中引用文献@cite(\"knuth1984\", \"doe2025\")与图@word.ref(\"fig_1\")以及序号@word.seq(\"Step\", format: .upper_roman)。\n",
        "\n",
        "@caption(.figure,label:\"fig_1\")[系统架构]\n",
        "@caption(\"Listing\",label:\"lst_1\")[核心代码]\n",
        "\n",
        "@math(number:.auto,label:\"eq_1\"){\n",
        "  E = m c^2\n",
        "}\n",
        "\n",
        "@bibliography(style:.gb_t_7714,hanging_indent:24pt)\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(messy);
    let twice = formatter.format(&once);
    assert_eq!(once, twice, "v0.33 formatting must be idempotent:\n{once}");
    assert!(formatter.check(&once));
    assert!(once.contains("bibliography {"));
    assert!(once.contains("style: .gb_t_7714"));
    assert!(once.contains("@caption(.figure, label: \"fig_1\")[系统架构]"));
    assert!(once.contains("@bibliography(style: .gb_t_7714, hanging_indent: 24pt)"));
    assert!(once.contains("@word.tof()"));
    assert!(once.contains("@word.tot()"));
    assert!(once.contains("@word.list_of(\"Listing\")"));

    let refs_bib = concat!(
        "@book{knuth1984, author = {Knuth, Donald E.}, title = {The TeXbook}, publisher = {Addison-Wesley}, year = {1984}}\n",
        "@article{doe2025, author = {Doe, Jane}, title = {Typesetting}, journal = {DocSys}, year = {2025}, volume = {1}, pages = {1--10}}\n",
    );
    let loader = word_dsl::InMemoryModuleLoader::new().with_file("refs.bib", refs_bib);
    let assets = word_dsl::FileSystemAssetStore::new(std::env::temp_dir())?;
    let inputs = word_dsl::InputValues::new();
    let raw_docx = Compiler::new()
        .build_with_modules(
            messy,
            Some("main.wdsl"),
            &inputs,
            &assets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let fmt_docx = Compiler::new()
        .build_with_modules(
            &once,
            Some("main.wdsl"),
            &inputs,
            &assets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, fmt_docx);
    Ok(())
}

#[test]
fn formatter_preserves_prose_style_and_prose_scope_idempotently() -> Result<(), Box<dyn Error>> {
    let messy = concat!(
        "---\n",
        "style body_cn: paragraph { indentation: { first_line: 24pt } }\n",
        "style quote_cn: paragraph { indentation: { start: 24pt } }\n",
        "settings{prose_style:styles.body_cn}\n",
        "---\n",
        "@document{\n",
        "@section(prose_style:styles.body_cn){\n",
        "# 第一章\n",
        "\n",
        "裸正文段落。\n",
        "\n",
        "@prose(styles.quote_cn){\n",
        "局部引文段落。\n",
        "}\n",
        "}\n",
        "}\n",
    );

    let formatter = Formatter::new();
    let once = formatter.format(messy);
    let twice = formatter.format(&once);
    assert_eq!(
        once, twice,
        "prose_style formatting must be idempotent:\n{once}"
    );
    assert!(formatter.check(&once));
    assert!(once.contains("prose_style: styles.body_cn"));
    assert!(once.contains("@prose(styles.quote_cn) {"));

    let raw_docx = Compiler::new()
        .build(messy, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let fmt_docx = Compiler::new()
        .build(&once, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(raw_docx, fmt_docx);
    Ok(())
}
