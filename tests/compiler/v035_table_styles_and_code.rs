use std::error::Error;
use std::io::{Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{
    AssetStore, BuildError, Compiler, DiagnosticCode, Formatter, InMemoryModuleLoader, InputValue,
    InputValues,
};
use zip::ZipArchive;

struct EmptyAssets;

impl AssetStore for EmptyAssets {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("no assets")
    }
}

fn read_zip_part(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut part = archive.by_name(name)?;
    let mut text = String::new();
    part.read_to_string(&mut text)?;
    Ok(text)
}

fn validate_ooxml(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut doc = WordprocessingDocument::new(Cursor::new(bytes))?;
    let errors = doc.validate()?;
    assert!(
        errors.is_empty(),
        "OOXML schema validation failed:\n{errors:#?}"
    );
    Ok(())
}

fn build_bytes(source: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let bytes = Compiler::new()
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    Ok(bytes)
}

#[test]
fn table_style_three_line_matches_explicit_table_byte_for_byte() -> Result<(), Box<dyn Error>> {
    let explicit_doc = concat!(
        "---\n",
        "style tbl_hdr: paragraph {\n",
        "  font: { size: 10.5pt, bold: true }\n",
        "  alignment: .center\n",
        "}\n",
        "style tbl_cell: paragraph {\n",
        "  font: { size: 10.5pt }\n",
        "  alignment: .center\n",
        "}\n",
        "---\n",
        "@table(\n",
        "  layout: .fixed,\n",
        "  width: 100%,\n",
        "  alignment: .center,\n",
        "  cell_margins: { top: 4pt, bottom: 4pt, left: 6pt, right: 6pt },\n",
        "  borders: {\n",
        "    top: { style: .single, size: 1.5pt, color: #000000 },\n",
        "    bottom: { style: .single, size: 1.5pt, color: #000000 },\n",
        "    left: { style: .none },\n",
        "    right: { style: .none },\n",
        "    inside_horizontal: { style: .none },\n",
        "    inside_vertical: { style: .none },\n",
        "  },\n",
        "  columns: [3cm, 5cm],\n",
        ") {\n",
        "  @thead(height: { value: 20pt, rule: .at_least }, allow_split: false) {\n",
        "    @cell(vertical_alignment: .center, borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } }) {\n",
        "      @p(style: styles.tbl_hdr)[Metric]\n",
        "    }\n",
        "    @cell(vertical_alignment: .center, borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } }) {\n",
        "      @p(style: styles.tbl_hdr)[Value]\n",
        "    }\n",
        "  }\n",
        "  @row(height: { value: 18pt, rule: .at_least }, allow_split: false) {\n",
        "    @cell(vertical_alignment: .center) {\n",
        "      @p(style: styles.tbl_cell)[PSNR]\n",
        "    }\n",
        "    @cell(vertical_alignment: .center) {\n",
        "      @p(style: styles.tbl_cell)[34.8 dB]\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let styled_doc = concat!(
        "---\n",
        "style tbl_hdr: paragraph {\n",
        "  font: { size: 10.5pt, bold: true }\n",
        "  alignment: .center\n",
        "}\n",
        "style tbl_cell: paragraph {\n",
        "  font: { size: 10.5pt }\n",
        "  alignment: .center\n",
        "}\n",
        "style three_line: table {\n",
        "  layout: .fixed\n",
        "  width: 100%\n",
        "  alignment: .center\n",
        "  cell_margins: { top: 4pt, bottom: 4pt, left: 6pt, right: 6pt }\n",
        "  borders: {\n",
        "    top: { style: .single, size: 1.5pt, color: #000000 },\n",
        "    bottom: { style: .single, size: 1.5pt, color: #000000 },\n",
        "    left: { style: .none },\n",
        "    right: { style: .none },\n",
        "    inside_horizontal: { style: .none },\n",
        "    inside_vertical: { style: .none },\n",
        "  }\n",
        "  header: {\n",
        "    height: { value: 20pt, rule: .at_least },\n",
        "    allow_split: false,\n",
        "    vertical_alignment: .center,\n",
        "    borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } },\n",
        "    paragraph_style: styles.tbl_hdr,\n",
        "  }\n",
        "  row: {\n",
        "    height: { value: 18pt, rule: .at_least },\n",
        "    allow_split: false,\n",
        "    vertical_alignment: .center,\n",
        "    paragraph_style: styles.tbl_cell,\n",
        "  }\n",
        "}\n",
        "---\n",
        "@table(style: styles.three_line, columns: [3cm, 5cm]) {\n",
        "  @thead {\n",
        "    @cell[Metric]\n",
        "    @cell[Value]\n",
        "  }\n",
        "  @row {\n",
        "    @cell[PSNR]\n",
        "    @cell[34.8 dB]\n",
        "  }\n",
        "}\n",
    );

    let explicit_bytes = build_bytes(explicit_doc)?;
    let styled_bytes = build_bytes(styled_doc)?;
    validate_ooxml(&styled_bytes)?;
    assert_eq!(
        read_zip_part(&explicit_bytes, "word/document.xml")?,
        read_zip_part(&styled_bytes, "word/document.xml")?
    );
    assert_eq!(explicit_bytes, styled_bytes);
    Ok(())
}

#[test]
fn table_style_zebra_striping_and_explicit_overrides() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "let items = [\"A\", \"B\", \"C\", \"D\"]\n",
        "style striped: table {\n",
        "  layout: .fixed\n",
        "  alignment: .center\n",
        "  borders: {\n",
        "    top: { style: .single, size: 1.5pt, color: #112233 },\n",
        "    bottom: { style: .single, size: 1.5pt, color: #112233 },\n",
        "  }\n",
        "  header: {\n",
        "    shading: { fill: #E8EEF5 },\n",
        "    vertical_alignment: .center,\n",
        "  }\n",
        "  row: {\n",
        "    shading: { fill: #FFFFFF },\n",
        "  }\n",
        "  zebra: { fill: #F5F8FC }\n",
        "}\n",
        "style dual_zebra: table {\n",
        "  zebra: {\n",
        "    odd: { fill: #FAFAFA },\n",
        "    even: { fill: #EDF2F7 },\n",
        "  }\n",
        "}\n",
        "---\n",
        "@table(style: styles.striped, alignment: .start, columns: [3cm, 3cm]) {\n",
        "  @thead { @cell[Key] @cell[Val] }\n",
        "  @for item in items {\n",
        "    @row { @cell[@item] @cell[ok] }\n",
        "  }\n",
        "  @row { @cell(shading: { fill: #FFE4B5, pattern: .clear })[Override] @cell[last] }\n",
        "}\n",
        "@table(style: styles.dual_zebra, columns: [3cm]) {\n",
        "  @row { @cell[odd1] }\n",
        "  @row { @cell[even2] }\n",
        "}\n",
    );

    let bytes = build_bytes(source)?;
    validate_ooxml(&bytes)?;
    let xml = read_zip_part(&bytes, "word/document.xml")?;

    // Header fill + alternating zebra fill + explicit cell shading override + alignment override
    assert!(xml.contains("w:fill=\"E8EEF5\""));
    assert!(xml.contains("w:fill=\"F5F8FC\""));
    assert!(xml.contains("w:fill=\"FFE4B5\""));
    assert!(xml.contains("w:fill=\"FAFAFA\""));
    assert!(xml.contains("w:fill=\"EDF2F7\""));
    assert!(xml.contains("w:jc w:val=\"start\""));
    assert!(xml.contains("w:color=\"112233\""));
    Ok(())
}

#[test]
fn table_style_cross_file_import_and_prose_cell_inheritance() -> Result<(), Box<dyn Error>> {
    let mut loader = InMemoryModuleLoader::new();
    loader.insert(
        "templates/tbl.wdsl",
        concat!(
            "---\n",
            "style tbl_hdr: paragraph {\n",
            "  font: { size: 10.5pt, bold: true }\n",
            "  alignment: .center\n",
            "}\n",
            "style tbl_cell: paragraph {\n",
            "  font: { size: 10.5pt }\n",
            "}\n",
            "style three_line: table {\n",
            "  layout: .fixed\n",
            "  alignment: .center\n",
            "  header: {\n",
            "    borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } },\n",
            "    paragraph_style: styles.tbl_hdr,\n",
            "  }\n",
            "  row: {\n",
            "    paragraph_style: styles.tbl_cell,\n",
            "  }\n",
            "}\n",
            "---\n",
        ),
    );
    let main_src = concat!(
        "---\n",
        "import \"templates/tbl.wdsl\" as tpl\n",
        "---\n",
        "@table(style: tpl.styles.three_line, columns: [4cm, 4cm]) {\n",
        "  @thead { @cell[Col1] @cell[Col2] }\n",
        "  @row {\n",
        "    @cell[Short]\n",
        "    @cell {\n",
        "      Block prose inherits tbl_cell.\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let inputs = InputValues::new();
    let bytes = Compiler::new()
        .build_with_modules(
            main_src,
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    validate_ooxml(&bytes)?;
    let xml = read_zip_part(&bytes, "word/document.xml")?;
    let styles_xml = read_zip_part(&bytes, "word/styles.xml")?;
    assert!(styles_xml.contains("w:name w:val=\"tbl_hdr\""));
    assert!(styles_xml.contains("w:name w:val=\"tbl_cell\""));
    assert_eq!(xml.matches("w:pStyle w:val=\"DslParagraph1\"").count(), 2);
    assert_eq!(xml.matches("w:pStyle w:val=\"DslParagraph2\"").count(), 2);
    Ok(())
}

#[test]
fn table_style_diagnostics_report_precise_codes() {
    let cases = [
        (
            "@table(style: styles.missing, columns: [2cm]) { @row { @cell[x] } }\n",
            DiagnosticCode::UnknownTableStyle,
        ),
        (
            "---\nstyle p: paragraph { alignment: .center }\n---\n\
             @table(style: styles.p, columns: [2cm]) { @row { @cell[x] } }\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "---\nstyle t: table { alignment: .center }\n---\n\
             @p(style: styles.t)[wrong]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "---\nstyle t: table { alignment: .center }\n---\n\
             @p[@span(style: styles.t)[wrong]]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "---\nstyle t: table { header: { paragraph_style: styles.t } }\n---\n@p[x]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "---\nstyle word.styles.normal: table { alignment: .center }\n---\n@p[x]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle t: table { alignment: .center }\nstyle t: table { alignment: .start }\n---\n@p[x]\n",
            DiagnosticCode::DuplicateStyle,
        ),
        (
            "---\nstyle t: table { unknown_prop: true }\n---\n@p[x]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle t: table { layout: .fixed }\n---\n\
             @table(style: styles.t, columns: [.auto]) { @row { @cell[x] } }\n",
            DiagnosticCode::InvalidTableWidth,
        ),
    ];

    for (source, expected) in cases {
        let Err(BuildError::InvalidSource(failure)) =
            Compiler::new().build(source, Cursor::new(Vec::new()))
        else {
            panic!("expected InvalidSource({expected}) for:\n{source}");
        };
        assert!(
            failure.diagnostics().iter().any(|d| d.code() == expected),
            "expected {expected} for:\n{source}\ngot: {:#?}",
            failure.diagnostics()
        );
    }
}

#[test]
fn code_block_rust_highlighting_line_numbers_title_and_highlight_lines()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style body_cn: paragraph {\n",
        "  indentation: { first_line_chars: 2.0 }\n",
        "  spacing: { line: { multiple: 1.5 } }\n",
        "}\n",
        "---\n",
        "@section(prose_style: styles.body_cn) {\n",
        "  正文段落。\n",
        "\n",
        "  @code(lang: \"rust\", line_numbers: true, start_line: 10, title: \"src/demo.rs\", highlight_lines: [11]) {\n",
        "    #[inline]\n",
        "    pub fn greet<'a>(name: &'a str) -> String {\n",
        "        // Keep braces inside strings and char literals balanced\n",
        "        let open = '{';\n",
        "        format!(\"{open}Hello, {name}!{}\", '}')\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let first = build_bytes(source)?;
    let second = build_bytes(source)?;
    assert_eq!(first, second, "@code compilation must be deterministic");
    validate_ooxml(&first)?;

    let xml = read_zip_part(&first, "word/document.xml")?;
    // Clean Typst-style card: neutral header tint, off-white body, calm highlight, uniform hairline border
    assert!(xml.contains("src/demo.rs"));
    assert!(xml.contains("w:fill=\"F1F1F4\""));
    assert!(xml.contains("w:fill=\"F8F8FA\""));
    assert!(xml.contains("w:fill=\"ECEFF4\""));
    assert!(xml.contains("w:color=\"E4E4E7\""));
    // Monospace font and Typst RAW_THEME palette (keyword #B60157, comment #8A8A8A, directive #1D6C76, string #298E0D)
    assert!(xml.contains("w:ascii=\"Consolas\""));
    assert!(xml.contains("w:val=\"B60157\""));
    assert!(xml.contains("w:val=\"8A8A8A\""));
    assert!(xml.contains("w:val=\"1D6C76\""));
    assert!(xml.contains("w:val=\"298E0D\""));
    // Quiet right-aligned line numbers starting at 10 (no box-drawing pipe clutter)
    assert!(xml.contains("10  "));
    assert!(xml.contains("11  "));
    assert!(!xml.contains("│ "));
    // Code paragraphs must disable snapToGrid and must NOT inherit body_cn (DslParagraph1)
    assert!(xml.contains("w:snapToGrid w:val=\"0\""));
    assert_eq!(xml.matches("w:pStyle w:val=\"DslParagraph1\"").count(), 1);
    Ok(())
}

#[test]
fn code_block_dark_theme_multi_language_and_dynamic_source() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  lang: string = \"python\"\n",
        "  snippet: string = \"def add(a, b):\\n    return a + b\"\n",
        "  show_nums: bool = true\n",
        "  title: string = \"math.py\"\n",
        "}\n",
        "---\n",
        "@code(lang: \"wdsl\", theme: .dark, line_numbers: true) {\n",
        "  style three_line: table {\n",
        "    layout: .fixed\n",
        "    borders: { top: { style: .single, size: 1.5pt, color: #000000 } }\n",
        "  }\n",
        "  @table(style: styles.three_line, columns: [50%, 50%]) {\n",
        "    @row { @cell[A] @cell[B] }\n",
        "  }\n",
        "}\n",
        "@code(lang: \"rust\", theme: .mono) {\n",
        "  pub fn id(x: i32) -> i32 { x }\n",
        "}\n",
        "@code(\"xml\") {\n",
        "  <!-- OOXML paragraph -->\n",
        "  <w:p><w:r><w:t xml:space=\"preserve\">hi</w:t></w:r></w:p>\n",
        "}\n",
        "@code(lang: params.lang, source: params.snippet, line_numbers: params.show_nums, title: params.title)\n",
    );

    let mut inputs = InputValues::new();
    inputs.insert("lang", InputValue::String("python".to_owned()));
    let bytes = Compiler::new()
        .build_with_inputs(source, &inputs, &EmptyAssets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    validate_ooxml(&bytes)?;
    let xml = read_zip_part(&bytes, "word/document.xml")?;

    // Refined Typst dark theme + monochrome academic print theme
    assert!(xml.contains("w:fill=\"1E2028\""));
    assert!(xml.contains("w:color=\"323644\""));
    assert!(xml.contains("w:fill=\"F8F8F8\""));
    assert!(xml.contains("w:color=\"DCDCDC\""));
    // Dynamic python source
    assert!(xml.contains("math.py"));
    assert!(xml.contains("def"));
    assert!(xml.contains("return"));
    // XML content preserved
    assert!(xml.contains("w:p"));
    assert!(xml.contains("xml:space"));
    Ok(())
}

#[test]
fn code_block_formatter_is_idempotent_and_preserves_verbatim_body() {
    let source = concat!(
        "@code(lang: \"rust\", line_numbers: true) {\n",
        "    fn main() {\n",
        "        let s = \"{unbalanced}\";\n",
        "        println!(\"{s}\");\n",
        "    }\n",
        "}\n",
    );
    let formatter = Formatter::new();
    let formatted_once = formatter.format(source);
    let formatted_twice = formatter.format(&formatted_once);
    assert_eq!(formatted_once, formatted_twice);
    assert!(formatted_once.contains("let s = \"{unbalanced}\";"));
    assert!(formatted_once.contains("println!(\"{s}\");"));
}

#[test]
fn code_block_diagnostics_report_precise_codes() {
    let cases = [
        (
            "@code(lang: \"rust\")\n",
            DiagnosticCode::MissingCodeArgument,
        ),
        (
            "@code(lang: \"rust\", source: \"fn main() {}\") { fn other() {} }\n",
            DiagnosticCode::InvalidCodeArgument,
        ),
        (
            "@code(lang: \"rust\", lang: \"python\") { x }\n",
            DiagnosticCode::DuplicateCodeArgument,
        ),
        (
            "@code(lang: \"rust\", unknown_opt: true) { x }\n",
            DiagnosticCode::UnsupportedCodeArgument,
        ),
        (
            "@code(lang: \"rust\", start_line: 0) { x }\n",
            DiagnosticCode::InvalidCodeArgument,
        ),
        (
            "@code(lang: \"rust\", tab_width: 0) { x }\n",
            DiagnosticCode::InvalidCodeArgument,
        ),
        (
            "@code(lang: \"rust\", theme: .neon) { x }\n",
            DiagnosticCode::InvalidCodeArgument,
        ),
        (
            "@code(lang: \"rust\", highlight_lines: [0]) { x }\n",
            DiagnosticCode::InvalidCodeArgument,
        ),
    ];

    for (source, expected) in cases {
        let Err(BuildError::InvalidSource(failure)) =
            Compiler::new().build(source, Cursor::new(Vec::new()))
        else {
            panic!("expected InvalidSource({expected}) for:\n{source}");
        };
        assert!(
            failure.diagnostics().iter().any(|d| d.code() == expected),
            "expected {expected} for:\n{source}\ngot: {:#?}",
            failure.diagnostics()
        );
    }
}
