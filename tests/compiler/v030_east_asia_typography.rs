use std::error::Error;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{BuildError, Compiler, DiagnosticCode};
use zip::ZipArchive;

use super::CompiledDocx;

fn read_part(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut part = archive.by_name(name)?;
    let mut contents = String::new();
    part.read_to_string(&mut contents)?;
    Ok(contents)
}

fn validate_ooxml(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut document = WordprocessingDocument::new(Cursor::new(bytes.to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

fn assert_invalid_source(
    source: &str,
    expected_code: DiagnosticCode,
) -> Result<(), Box<dyn Error>> {
    let result = Compiler::new().build(source, Cursor::new(Vec::new()));
    let Err(BuildError::InvalidSource(failure)) = result else {
        return Err(io::Error::other(format!("invalid source compiled: {source:?}")).into());
    };
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == expected_code),
        "expected {expected_code} for {source:?}, got: {:#?}",
        failure.diagnostics()
    );
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

#[test]
fn settings_preamble_emits_schema_valid_word_settings_and_doc_defaults()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "settings {\n",
        "  punctuation_compression: .compress\n",
        "  punctuation_kerning: false\n",
        "  east_asia_layout: true\n",
        "  default_tab_stop: 21pt\n",
        "  latin_language: \"en-US\"\n",
        "  east_asia_language: \"zh-CN\"\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section {\n",
        "    @header(kind: .even) { @p[偶数页眉 @word.page()] }\n",
        "    @p[正文内容，标点压缩测试。]\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let settings_xml = read_part(first.bytes(), "word/settings.xml")?;
    assert!(settings_xml.contains("<w:defaultTabStop w:val=\"420\"/>"));
    assert!(settings_xml.contains("<w:evenAndOddHeaders/>"));
    assert!(settings_xml.contains("<w:noPunctuationKerning/>"));
    assert!(settings_xml.contains("<w:characterSpacingControl w:val=\"compressPunctuation\"/>"));
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));
    assert!(settings_xml.contains("<w:compat><w:balanceSingleByteDoubleByteWidth/><w:adjustLineHeightInTable/><w:useFELayout/><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>"));
    assert!(settings_xml.contains("<w:themeFontLang w:val=\"en-US\" w:eastAsia=\"zh-CN\"/>"));

    let styles_xml = read_part(first.bytes(), "word/styles.xml")?;
    assert!(styles_xml.contains("<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val=\"en-US\" w:eastAsia=\"zh-CN\"/></w:rPr></w:rPrDefault></w:docDefaults>"));
    validate_ooxml(first.bytes())?;

    let alt_source = concat!(
        "---\n",
        "settings {\n",
        "  punctuation_compression: .compress_and_kana\n",
        "  punctuation_kerning: true\n",
        "  east_asia_layout: false\n",
        "}\n",
        "---\n",
        "Alternative settings.\n",
    );
    let alt = CompiledDocx::compile(alt_source)?;
    let alt_settings = read_part(alt.bytes(), "word/settings.xml")?;
    assert!(alt_settings.contains("<w:noPunctuationKerning w:val=\"0\"/>"));
    assert!(
        alt_settings
            .contains("<w:characterSpacingControl w:val=\"compressPunctuationAndJapaneseKana\"/>")
    );
    assert!(!alt_settings.contains("<w:compat>"));
    validate_ooxml(alt.bytes())?;
    Ok(())
}

#[test]
fn section_doc_grid_and_paragraph_line_unit_spacing_emit_schema_valid_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style heading_grid: paragraph {\n",
        "  based_on: word.styles.normal\n",
        "  spacing: { before_lines: 1.0, after_lines: 0.5, line: { multiple: 1.5 } }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section(doc_grid: { type: .lines, line_pitch: 15.6pt, char_space: 0 }) {\n",
        "    @p(style: styles.heading_grid)[按行网格排版]\n",
        "    @p(spacing: { before: 12pt, before_lines: 0.5, after: 6pt, after_lines: 0.25, line: { exact: 20pt } })[混合段距]\n",
        "  }\n",
        "  @section(doc_grid: { type: .lines_and_chars, line_pitch: 16pt, char_space: -2048 }) {\n",
        "    @p(indentation: { start: -1.55pt, end: -6pt }, spacing: { before_lines: 0, after_lines: 1.5 })[负字距网格]\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let styles_xml = read_part(first.bytes(), "word/styles.xml")?;
    assert!(
        styles_xml.contains(
            "<w:spacing w:beforeLines=\"100\" w:afterLines=\"50\" w:line=\"360\" w:lineRule=\"auto\"/>"
        ),
        "unexpected styles.xml: {styles_xml}"
    );

    let doc_xml = first.main_document_xml();
    assert!(
        doc_xml.contains("<w:docGrid w:type=\"lines\" w:linePitch=\"312\" w:charSpace=\"0\"/>"),
        "missing first section docGrid: {doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<w:docGrid w:type=\"linesAndChars\" w:linePitch=\"320\" w:charSpace=\"-2048\"/>"
        ),
        "missing second section docGrid: {doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<w:spacing w:before=\"240\" w:beforeLines=\"50\" w:after=\"120\" w:afterLines=\"25\" w:line=\"400\" w:lineRule=\"exact\"/>"
        ),
        "missing combined spacing attributes in schema order: {doc_xml}"
    );
    assert!(doc_xml.contains("<w:spacing w:beforeLines=\"0\" w:afterLines=\"150\"/>"));
    assert!(doc_xml.contains("<w:ind w:start=\"-31\" w:end=\"-120\"/>"));
    validate_ooxml(first.bytes())?;
    Ok(())
}

#[test]
fn inline_fit_width_emits_deterministic_ids_and_style_fit_text() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style label_fit: character {\n",
        "  font: { fit_width: 42pt }\n",
        "}\n",
        "---\n",
        "@p[@span(fit_width: 48pt)[日期]：@span(fit_width: 48pt)[日期] 与 @span(fit_width: 60pt)[作@span(bold: true)[者]] 以及 @span(style: styles.label_fit)[专业]]\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let styles_xml = read_part(first.bytes(), "word/styles.xml")?;
    assert!(
        styles_xml.contains("<w:fitText w:val=\"840\"/>"),
        "expected style fitText without id: {styles_xml}"
    );

    let doc_xml = first.main_document_xml();
    assert!(doc_xml.contains("<w:fitText w:val=\"960\" w:id=\"1\"/>"));
    assert!(doc_xml.contains("<w:fitText w:val=\"960\" w:id=\"2\"/>"));
    // Both runs inside `@span(fit_width: 60pt)[作**者**]` share `w:id="3"`.
    let group3_count = doc_xml
        .matches("<w:fitText w:val=\"1200\" w:id=\"3\"/>")
        .count();
    assert_eq!(
        group3_count, 2,
        "multi-run fit_width span should share one w:id: {doc_xml}"
    );
    validate_ooxml(first.bytes())?;
    Ok(())
}

#[test]
fn textbox_vertical_typography_alignment_fill_and_border_emit_schema_valid_ooxml()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@textbox(\n",
        "  width: 15.65mm,\n",
        "  height: 237.5mm,\n",
        "  x: 70.94mm,\n",
        "  y: 2.03mm,\n",
        "  horizontal_relative_to: .column,\n",
        "  vertical_relative_to: .paragraph,\n",
        "  wrap: .behind_text,\n",
        "  wrap_margins: { top: 0pt, right: 9pt, bottom: 0pt, left: 9pt },\n",
        "  text_direction: .vertical_rotated,\n",
        "  vertical_alignment: .top,\n",
        "  fill: #FFFFFF,\n",
        "  border: { width: 0.75pt, color: #000000 },\n",
        ") {\n",
        "  @p[哈尔滨工程大学]\n",
        "}\n",
        "@textbox(\n",
        "  width: 4cm,\n",
        "  height: 2cm,\n",
        "  text_direction: .bottom_to_top,\n",
        "  vertical_alignment: .center,\n",
        "  fill: .none,\n",
        "  border: { color: #336699 },\n",
        ") {\n",
        "  @p[Rotated]\n",
        "}\n",
        "@textbox(width: 4cm, height: 2cm) {\n",
        "  @p[Legacy Defaults]\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let doc_xml = first.main_document_xml();
    assert!(
        doc_xml.contains("<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>"),
        "missing white solidFill: {doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:ln>"
        ),
        "missing 0.75pt black border: {doc_xml}"
    );
    assert!(
        doc_xml.contains("<wps:bodyPr vert=\"eaVert\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" anchor=\"t\"/>"),
        "missing eaVert + anchor=t bodyPr: {doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"336699\"/></a:solidFill></a:ln>"
        ),
        "missing default-width colored border: {doc_xml}"
    );
    assert!(
        doc_xml.contains("vert=\"vert270\"") && doc_xml.contains("anchor=\"ctr\""),
        "missing vert270 / ctr on second textbox: {doc_xml}"
    );
    assert!(
        doc_xml
            .contains("<wps:bodyPr lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\"/>"),
        "legacy default textbox must omit vert and anchor: {doc_xml}"
    );
    validate_ooxml(first.bytes())?;
    Ok(())
}

#[test]
fn invalid_v030_inputs_report_stable_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        // Settings errors
        (
            "---\nsettings { east_asia_layout: true }\nsettings { default_tab_stop: 21pt }\n---\nBody\n",
            DiagnosticCode::DuplicateSettings,
        ),
        (
            "---\nsettings { east_asia_layout: true\neast_asia_layout: false }\n---\nBody\n",
            DiagnosticCode::DuplicateSettingsProperty,
        ),
        (
            "---\nsettings {}\n---\nBody\n",
            DiagnosticCode::InvalidSettingsProperty,
        ),
        (
            "---\nsettings { punctuation_compression: .bogus }\n---\nBody\n",
            DiagnosticCode::InvalidSettingsProperty,
        ),
        (
            "---\nsettings { default_tab_stop: 0pt }\n---\nBody\n",
            DiagnosticCode::InvalidSettingsProperty,
        ),
        (
            "---\nsettings { latin_language: \"123\" }\n---\nBody\n",
            DiagnosticCode::InvalidSettingsProperty,
        ),
        (
            "---\nsettings { unknown_flag: true }\n---\nBody\n",
            DiagnosticCode::UnsupportedSettingsProperty,
        ),
        // Section doc_grid errors
        (
            "@document { @section(doc_grid: {}) { @p[x] } }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@document { @section(doc_grid: { type: .unknown }) { @p[x] } }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@document { @section(doc_grid: { line_pitch: 0pt }) { @p[x] } }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@document { @section(doc_grid: { bogus: 1 }) { @p[x] } }\n",
            DiagnosticCode::UnsupportedSectionArgument,
        ),
        // Paragraph before_lines / after_lines errors
        (
            "@p(spacing: { before_lines: -1 })[x]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(spacing: { after_lines: 0.123 })[x]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(spacing: { before_lines: 400 })[x]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { start: -2000pt })[x]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        // Inline fit_width errors
        (
            "@p[@span(fit_width: 0pt)[日期]]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "@p[@span(fit_width: -12pt)[日期]]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "@p[@span(fit_width: 2000pt)[日期]]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        // Textbox visual/vertical errors
        (
            "@textbox(width: 4cm, height: 2cm, text_direction: .diagonal) { @p[x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "@textbox(width: 4cm, height: 2cm, vertical_alignment: .middle) { @p[x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "@textbox(width: 4cm, height: 2cm, fill: .solid) { @p[x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "@textbox(width: 4cm, height: 2cm, border: {}) { @p[x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "@textbox(width: 4cm, height: 2cm, border: { width: 0pt }) { @p[x] }\n",
            DiagnosticCode::InvalidTextboxArgument,
        ),
        (
            "@textbox(width: 4cm, height: 2cm, border: { style: .single }) { @p[x] }\n",
            DiagnosticCode::UnsupportedTextboxArgument,
        ),
        // Inline symbol errors
        (
            "@p[@symbol(font: \"Wingdings 2\")]\n",
            DiagnosticCode::MissingSymbolArgument,
        ),
        (
            "@p[@symbol(char: \"F052\")]\n",
            DiagnosticCode::MissingSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", font: \"Symbol\", char: \"F052\")]\n",
            DiagnosticCode::DuplicateSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: \"F052\", char: \"0052\")]\n",
            DiagnosticCode::DuplicateSymbolArgument,
        ),
        (
            "@p[@symbol(\"Wingdings 2\", char: \"F052\")]\n",
            DiagnosticCode::UnsupportedSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: \"F052\", size: 12pt)]\n",
            DiagnosticCode::UnsupportedSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"\", char: \"F052\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"   \", char: \"F052\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"01234567890123456789012345678901\", char: \"F052\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: \"0000\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: \"ZZZZ\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: \"10000\")]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        (
            "@p[@symbol(font: \"Wingdings 2\", char: 61522)]\n",
            DiagnosticCode::InvalidSymbolArgument,
        ),
        // Section different_first_page errors
        (
            "@section(different_first_page: 1) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(different_first_page: false) { @header(.first) { @p[x] } @p[y] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(different_first_page: false, different_first_page: true) { @p[x] }\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        // Built-in TOC style errors
        (
            "---\nstyle word.styles.toc0: paragraph { alignment: .left }\n---\nBody\n",
            DiagnosticCode::UnknownStyle,
        ),
        (
            "---\nstyle word.styles.toc1: paragraph { alignment: .left }\nstyle word.styles.toc1: paragraph { alignment: .center }\n---\nBody\n",
            DiagnosticCode::DuplicateStyle,
        ),
    ];

    for (source, code) in cases {
        assert_invalid_source(source, code)?;
    }
    Ok(())
}

#[test]
fn inline_symbol_emits_schema_valid_ooxml_across_stories_and_spans() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@section {\n",
        "  @header {\n",
        "    @p[@symbol(font: \"Symbol\", char: \"0x00A9\") Header]\n",
        "  }\n",
        "  @p[本论文（@symbol(font: \"Wingdings 2\", char: \"f052\")在授予学位后即可）]\n",
        "  @p[@span(size: 14pt, bold: true)[@symbol(font: \"Wingdings 2\", char: \"U+52\")]]\n",
        "  @p[@link(\"https://example.com\")[@symbol(font: \"Wingdings\", char: \"00FC\") OK]]\n",
        "  @p[@ins(author: \"Alice\")[@symbol(font: \"Wingdings 2\", char: \"F052\")]]\n",
        "  @p[@del(author: \"Bob\")[@symbol(font: \"Wingdings 2\", char: \"F052\")]]\n",
        "  @table(columns: [6cm]) {\n",
        "    @row { @cell[@symbol(font: \"Wingdings 2\", char: \"F052\") Checked] }\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes, second.bytes);
    validate_ooxml(&first.bytes)?;

    let document_xml = read_part(&first.bytes, "word/document.xml")?;
    let header_xml = read_part(&first.bytes, "word/header1.xml")?;

    assert!(header_xml.contains("<w:sym w:font=\"Symbol\" w:char=\"00A9\"/>"));
    assert!(document_xml.contains("<w:sym w:font=\"Wingdings 2\" w:char=\"F052\"/>"));
    assert!(document_xml.contains(
        "<w:r><w:rPr><w:b/><w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/></w:rPr><w:sym w:font=\"Wingdings 2\" w:char=\"0052\"/></w:r>"
    ));
    assert!(document_xml.contains("<w:sym w:font=\"Wingdings\" w:char=\"00FC\"/>"));
    assert!(document_xml.contains("<w:ins "));
    assert!(document_xml.contains("<w:del "));
    Ok(())
}

#[test]
fn section_different_first_page_false_clears_inherited_title_pg() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@document {\n",
        "  @section {\n",
        "    @header(.first) {}\n",
        "    @header(.default) { @p[Title default] }\n",
        "    @p[Titlepage]\n",
        "  }\n",
        "  @section(different_first_page: false) {\n",
        "    @header(.default) { @p[Abstract header] }\n",
        "    @p[Abstract]\n",
        "  }\n",
        "  @section {\n",
        "    @p[Chapter 1]\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes, second.bytes);
    validate_ooxml(&first.bytes)?;

    let document_xml = read_part(&first.bytes, "word/document.xml")?;
    assert_eq!(
        document_xml.matches("<w:titlePg/>").count(),
        1,
        "only section 1 should emit <w:titlePg/> when section 2 sets different_first_page: false: {document_xml}"
    );
    Ok(())
}

#[test]
fn builtin_toc_styles_emit_schema_valid_ooxml_on_demand() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style word.styles.toc1: paragraph {\n",
        "  font: { family: { east_asia: \"黑体\", ascii: \"Times New Roman\", high_ansi: \"Times New Roman\", complex_script: \"Times New Roman\" }, size: .小四, all_caps: true }\n",
        "  alignment: .left\n",
        "  spacing: { before: 0pt, after: 0pt, line: { exact: 22pt } }\n",
        "  tabs: [{ position: 446.55pt, alignment: .end, leader: .middle_dot }]\n",
        "}\n",
        "style word.styles.toc2: paragraph {\n",
        "  font: { size: .小四, small_caps: true }\n",
        "  alignment: .left\n",
        "  indentation: { start_chars: 2.0 }\n",
        "  spacing: { before: 0pt, after: 0pt, line: { exact: 22pt } }\n",
        "}\n",
        "style word.styles.toc3: paragraph {\n",
        "  font: { size: .小四 }\n",
        "  alignment: .left\n",
        "  indentation: { start_chars: 4.0, end: -1.45pt }\n",
        "  spacing: { before: 0pt, after: 0pt, line: { exact: 22pt } }\n",
        "}\n",
        "---\n",
        "@word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)\n",
        "# Chapter 1\n",
        "## Section 1.1\n",
        "### Subsection 1.1.1\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes, second.bytes);
    validate_ooxml(&first.bytes)?;

    let styles_xml = read_part(&first.bytes, "word/styles.xml")?;
    assert!(styles_xml.contains(
        "<w:style w:type=\"paragraph\" w:styleId=\"TOC1\"><w:name w:val=\"toc 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"39\"/><w:unhideWhenUsed/><w:qFormat/>"
    ));
    assert!(
        styles_xml
            .contains("<w:style w:type=\"paragraph\" w:styleId=\"TOC2\"><w:name w:val=\"toc 2\"/>")
    );
    assert!(
        styles_xml
            .contains("<w:style w:type=\"paragraph\" w:styleId=\"TOC3\"><w:name w:val=\"toc 3\"/>")
    );
    assert!(!styles_xml.contains("w:styleId=\"TOC4\""));
    assert!(styles_xml.contains("<w:caps/>"));
    assert!(styles_xml.contains("<w:smallCaps/>"));
    assert!(styles_xml.contains("w:startChars=\"400\""));
    assert!(styles_xml.contains("w:end=\"-29\""));
    Ok(())
}
