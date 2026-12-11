use std::collections::BTreeSet;
use std::error::Error;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{AssetStore, BuildError, Compiler, DiagnosticCode, InputValue, InputValues};
use zip::ZipArchive;

use super::{CompiledDocx, TEST_JPEG, TEST_PNG};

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

fn patched_png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = TEST_PNG.to_vec();
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    bytes
}

fn patched_jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut bytes = TEST_JPEG.to_vec();
    let mut cursor = 2_usize;
    while cursor + 9 < bytes.len() {
        if bytes[cursor] == 0xff && bytes[cursor + 1] == 0xc0 {
            // SOF0 payload: [len_hi, len_lo, precision, height_hi, height_lo, width_hi, width_lo]
            bytes[cursor + 5..cursor + 7].copy_from_slice(&height.to_be_bytes());
            bytes[cursor + 7..cursor + 9].copy_from_slice(&width.to_be_bytes());
            return bytes;
        }
        cursor += 1;
    }
    panic!("TEST_JPEG does not contain SOF0 marker");
}

struct V029Assets;

impl AssetStore for V029Assets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "wide.png" => Ok(patched_png(400, 200)),
            "tall.jpg" => Ok(patched_jpeg(300, 600)),
            "icon.png" => Ok(patched_png(20, 20)),
            "extreme.png" => Ok(patched_png(1, 10_000)),
            _ => Err("asset not found"),
        }
    }
}

fn assert_invalid_source(
    source: &str,
    expected_code: DiagnosticCode,
) -> Result<(), Box<dyn Error>> {
    let result = Compiler::new().build_with_assets(source, &V029Assets, Cursor::new(Vec::new()));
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
fn consecutive_at_interpolations_compile_while_emails_stay_literal() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params { title_a: string, title_b: string }\n",
        "let prefix = \"Pre\"\n",
        "let suffix = \"Suf\"\n",
        "---\n",
        "@params.title_a@params.title_b | @prefix@suffix | mail: author@example.edu\n",
        "@p[@params.title_a@params.title_b and contact@example.com]\n",
    );
    let mut inputs = InputValues::new();
    inputs.insert("title_a", InputValue::String("基于数据增强的".to_owned()));
    inputs.insert("title_b", InputValue::String("高光去除研究".to_owned()));

    let bytes = Compiler::new()
        .build_with_inputs(source, &inputs, &V029Assets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let document_xml = read_part(&bytes, "word/document.xml")?;
    assert!(document_xml.contains("基于数据增强的高光去除研究"));
    assert!(document_xml.contains("PreSuf"));
    assert!(document_xml.contains("author@example.edu"));
    assert!(document_xml.contains("contact@example.com"));
    validate_ooxml(&bytes)?;
    Ok(())
}

#[test]
fn nonnegative_zero_spacing_and_indentation_emit_explicit_zero_overrides()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style zeroed: paragraph {\n",
        "  based_on: word.styles.normal\n",
        "  spacing: { before: 0pt, after: 0mm }\n",
        "  indentation: { start: 0cm, end: 0in, first_line: 0pt }\n",
        "}\n",
        "---\n",
        "@p(style: styles.zeroed)[Reset spacing and first line]\n",
        "@p(spacing: { before: 0pt, after: 0pt }, indentation: { start: 0pt, hanging: 0pt })[Reset hanging]\n",
        "@table(columns: [2in], indent: 0pt, cell_spacing: 0pt, cell_margins: { top: 0pt, right: 5.4pt, bottom: 0pt, left: 5.4pt }) {\n",
        "  @row(height: 0pt) { @cell(margins: { top: 0pt, bottom: 0pt })[Zero table margins] }\n",
        "}\n",
    );
    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let styles_xml = read_part(first.bytes(), "word/styles.xml")?;
    assert!(
        styles_xml.contains("w:before=\"0\" w:after=\"0\""),
        "expected explicit zero spacing in styles.xml: {styles_xml}"
    );
    assert!(
        styles_xml.contains("w:start=\"0\" w:end=\"0\" w:firstLine=\"0\""),
        "expected explicit zero indentation in styles.xml: {styles_xml}"
    );
    let doc_xml = first.main_document_xml();
    assert!(doc_xml.contains("w:before=\"0\" w:after=\"0\""));
    assert!(doc_xml.contains("w:start=\"0\" w:hanging=\"0\""));
    validate_ooxml(first.bytes())?;

    // Negative spacing/indent and zero line-spacing / zero tab stops remain rejected.
    for (bad, code) in [
        (
            "@p(spacing: { before: -1pt })[bad]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(indentation: { first_line: -2pt })[bad]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(spacing: { line: { exact: 0pt } })[bad]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(spacing: { line: { at_least: 0pt } })[bad]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
        (
            "@p(tabs: [{ position: 0pt, alignment: .left }])[bad]\n",
            DiagnosticCode::InvalidParagraphArgument,
        ),
    ] {
        assert_invalid_source(bad, code)?;
    }
    Ok(())
}

#[test]
fn section_break_type_page_numbering_and_empty_header_footer_clear_inheritance()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@document {\n",
        "  @section {\n",
        "    @header {}\n",
        "    @footer {}\n",
        "    @p[Cover]\n",
        "  }\n",
        "  @section(\n",
        "    break_type: .odd_page,\n",
        "    page_numbering: { format: .upper_roman, start: 1 },\n",
        "    line_numbering: { count_by: 1, restart: .page },\n",
        "    columns: { count: 2 },\n",
        "  ) {\n",
        "    @header { @p[Front Header] }\n",
        "    @footer { @p[@word.page()] }\n",
        "    @p[Front Matter]\n",
        "  }\n",
        "  @section(\n",
        "    break_type: .continuous,\n",
        "    page_numbering: { format: .decimal, start: 1 },\n",
        "  ) {\n",
        "    @p[Body Section]\n",
        "  }\n",
        "  @section(\n",
        "    break_type: .even_page,\n",
        "    page_numbering: { format: .lower_letter, start: 0 },\n",
        "  ) {\n",
        "    @header(kind: .even) {}\n",
        "    @p[Final Appendix]\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let doc_xml = first.main_document_xml();
    assert!(doc_xml.contains("<w:type w:val=\"oddPage\"/>"));
    assert!(doc_xml.contains("<w:type w:val=\"continuous\"/>"));
    assert!(doc_xml.contains("<w:type w:val=\"evenPage\"/>"));
    assert!(doc_xml.contains("<w:pgNumType w:fmt=\"upperRoman\" w:start=\"1\"/>"));
    assert!(doc_xml.contains("<w:pgNumType w:fmt=\"decimal\" w:start=\"1\"/>"));
    assert!(doc_xml.contains("<w:pgNumType w:fmt=\"lowerLetter\" w:start=\"0\"/>"));

    // Verify exact CT_SectPr child order: w:lnNumType < w:pgNumType < w:cols
    let ln_pos = doc_xml
        .find("<w:lnNumType ")
        .expect("section 2 has w:lnNumType");
    let pgnum_pos = doc_xml
        .find("<w:pgNumType w:fmt=\"upperRoman\"")
        .expect("section 2 has w:pgNumType");
    let cols_pos = doc_xml.find("<w:cols ").expect("section 2 has w:cols");
    assert!(ln_pos < pgnum_pos && pgnum_pos < cols_pos);

    // Empty header/footer emit schema-valid empty <w:p></w:p> inside header/footer parts.
    let header1 = read_part(first.bytes(), "word/header1.xml")?;
    let footer1 = read_part(first.bytes(), "word/footer1.xml")?;
    assert!(header1.contains("<w:p></w:p>"), "header1: {header1}");
    assert!(footer1.contains("<w:p></w:p>"), "footer1: {footer1}");

    validate_ooxml(first.bytes())?;

    // Invalid section break_type and page_numbering diagnostics without writing.
    for (bad, code) in [
        (
            "@section(break_type: .bogus) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(break_type: .odd_page, break_type: .continuous) { @p[x] }\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        (
            "@section(page_numbering: {}) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page_numbering: { format: .bullet }) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page_numbering: { start: -1 }) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page_numbering: { start: 40000 }) { @p[x] }\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page_numbering: { format: .decimal, extra: 1 }) { @p[x] }\n",
            DiagnosticCode::UnsupportedSectionArgument,
        ),
    ] {
        assert_invalid_source(bad, code)?;
    }
    Ok(())
}

#[test]
fn builtin_normal_and_heading_styles_customize_and_merge_with_numbering()
-> Result<(), Box<dyn Error>> {
    // 1. Normal-only customization must emit word/styles.xml even without headings or custom styles.
    let normal_only = concat!(
        "---\n",
        "style word.styles.normal: paragraph {\n",
        "  font: { family: { ascii: \"Times New Roman\", east_asia: \"宋体\" }, size: 12pt }\n",
        "  spacing: { before: 0pt, after: 0pt, line: { exact: 20pt } }\n",
        "  alignment: .justified\n",
        "}\n",
        "---\n",
        "Plain paragraph inheriting Normal.\n",
    );
    let normal_docx = CompiledDocx::compile(normal_only)?;
    let normal_styles_xml = read_part(normal_docx.bytes(), "word/styles.xml")?;
    assert!(normal_styles_xml.contains("w:styleId=\"Normal\""));
    assert!(normal_styles_xml.contains("w:eastAsia=\"宋体\""));
    assert!(normal_styles_xml.contains("w:jc w:val=\"both\""));
    validate_ooxml(normal_docx.bytes())?;

    // 2. Combined Normal + Heading1 + Heading2 + apply_to_headings numbering.
    let combined = concat!(
        "---\n",
        "numbering thesis_headings {\n",
        "  apply_to_headings: true\n",
        "  levels: [\n",
        "    { format: .decimal, text: \"第%1章\", suffix: .space },\n",
        "    { format: .decimal, text: \"%1.%2\", suffix: .space },\n",
        "  ]\n",
        "}\n",
        "style word.styles.normal: paragraph {\n",
        "  font: { family: { ascii: \"Times New Roman\", east_asia: \"宋体\" }, size: 12pt }\n",
        "  spacing: { before: 0pt, after: 0pt }\n",
        "}\n",
        "style word.styles.heading1: paragraph {\n",
        "  font: { family: { east_asia: \"黑体\" }, size: 16pt, bold: true }\n",
        "  alignment: .center\n",
        "  page_break_before: true\n",
        "  spacing: { before: 24pt, after: 18pt }\n",
        "}\n",
        "style word.styles.heading2: paragraph {\n",
        "  font: { family: { east_asia: \"黑体\" }, size: 14pt, bold: true }\n",
        "  keep_with_next: false\n",
        "}\n",
        "---\n",
        "# 绪论\n",
        "## 研究背景\n",
        "正文内容。\n",
    );
    let first = CompiledDocx::compile(combined)?;
    let second = CompiledDocx::compile(combined)?;
    assert_eq!(first.bytes(), second.bytes());

    let styles_xml = read_part(first.bytes(), "word/styles.xml")?;
    let h1_start = styles_xml
        .find("w:styleId=\"Heading1\"")
        .expect("Heading1 present");
    let h1_end = styles_xml[h1_start..]
        .find("</w:style>")
        .expect("Heading1 closing tag")
        + h1_start;
    let h1_xml = &styles_xml[h1_start..h1_end];
    assert!(
        h1_xml.contains("<w:keepNext/>"),
        "Heading1 default keepNext preserved: {h1_xml}"
    );
    assert!(
        h1_xml.contains("<w:keepLines/>"),
        "Heading1 default keepLines preserved: {h1_xml}"
    );
    assert!(
        h1_xml.contains("<w:pageBreakBefore/>"),
        "Heading1 pageBreakBefore: {h1_xml}"
    );
    assert!(
        h1_xml.contains("<w:numPr>"),
        "Heading1 linked numbering preserved: {h1_xml}"
    );
    assert!(
        h1_xml.contains("<w:jc w:val=\"center\"/>"),
        "Heading1 centered: {h1_xml}"
    );
    assert!(
        h1_xml.contains("<w:outlineLvl w:val=\"0\"/>"),
        "Heading1 outlineLvl 0: {h1_xml}"
    );
    assert!(
        h1_xml.contains("w:eastAsia=\"黑体\""),
        "Heading1 rPr: {h1_xml}"
    );

    let h2_start = styles_xml
        .find("w:styleId=\"Heading2\"")
        .expect("Heading2 present");
    let h2_end = styles_xml[h2_start..]
        .find("</w:style>")
        .expect("Heading2 closing tag")
        + h2_start;
    let h2_xml = &styles_xml[h2_start..h2_end];
    assert!(
        !h2_xml.contains("<w:keepNext/>"),
        "Heading2 explicit keep_with_next: false must omit w:keepNext: {h2_xml}"
    );
    assert!(h2_xml.contains("<w:outlineLvl w:val=\"1\"/>"));

    validate_ooxml(first.bytes())?;

    // Invalid built-in style diagnostics without writing.
    for (bad, code) in [
        (
            "---\nstyle word.styles.normal: character { font: { bold: true } }\n---\nhi\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle base: paragraph {}\nstyle word.styles.normal: paragraph { based_on: styles.base }\n---\nhi\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "---\nstyle word.styles.heading10: paragraph {}\n---\nhi\n",
            DiagnosticCode::UnknownStyle,
        ),
        (
            "---\nstyle word.styles.heading1: paragraph {}\nstyle word.styles.heading1: paragraph {}\n---\nhi\n",
            DiagnosticCode::DuplicateStyle,
        ),
    ] {
        assert_invalid_source(bad, code)?;
    }
    Ok(())
}

#[test]
fn word_style_ref_emits_locale_independent_fields_and_sets_update_fields()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style custom_title: paragraph { font: { bold: true } }\n",
        "style word.styles.heading1: paragraph { font: { bold: true } }\n",
        "---\n",
        "@document {\n",
        "  @section {\n",
        "    @header {\n",
        "      @p[@word.style_ref(word.styles.heading1, number: true) @word.style_ref(word.styles.heading1)]\n",
        "    }\n",
        "    @footer {\n",
        "      @p[@word.style_ref(style: word.styles.normal) / @word.style_ref(styles.custom_title)]\n",
        "    }\n",
        "    # 第一章 绪论\n",
        "    @p(style: styles.custom_title)[自定义标题]\n",
        "    @p[Body ref: @word.style_ref(word.styles.heading2)]\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let header_xml = read_part(first.bytes(), "word/header1.xml")?;
    let footer_xml = read_part(first.bytes(), "word/footer1.xml")?;
    let settings_xml = read_part(first.bytes(), "word/settings.xml")?;
    assert!(
        header_xml.contains("w:instr=\" STYLEREF 1 \\n \" w:dirty=\"true\""),
        "header1: {header_xml}"
    );
    assert!(
        header_xml.contains("w:instr=\" STYLEREF 1 \" w:dirty=\"true\""),
        "header1: {header_xml}"
    );
    assert!(
        footer_xml.contains("w:instr=\" STYLEREF &quot;Normal&quot; \" w:dirty=\"true\""),
        "footer1: {footer_xml}"
    );
    assert!(
        footer_xml.contains("w:instr=\" STYLEREF &quot;custom_title&quot; \" w:dirty=\"true\""),
        "footer1: {footer_xml}"
    );
    assert!(
        first
            .main_document_xml()
            .contains("w:instr=\" STYLEREF 2 \" w:dirty=\"true\"")
    );
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));
    validate_ooxml(first.bytes())?;

    // Invalid style_ref usages.
    for (bad, code) in [
        (
            "@p[@word.style_ref()]\n",
            DiagnosticCode::MissingFieldArgument,
        ),
        (
            "---\nstyle accent: character { font: { bold: true } }\n---\n@p[@word.style_ref(styles.accent)]\n",
            DiagnosticCode::WrongStyleKind,
        ),
        (
            "@p[@word.style_ref(styles.missing)]\n",
            DiagnosticCode::UnknownStyle,
        ),
        (
            "@p[@word.style_ref(word.styles.heading0)]\n",
            DiagnosticCode::UnknownStyle,
        ),
        (
            "@p[@word.style_ref(word.styles.heading1, number: \"yes\")]\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "@p[@word.style_ref(word.styles.heading1, style: word.styles.heading2)]\n",
            DiagnosticCode::DuplicateFieldArgument,
        ),
    ] {
        assert_invalid_source(bad, code)?;
    }
    Ok(())
}

#[test]
fn images_support_proportional_scaling_block_alignment_keep_with_next_and_inline_stories()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "@document {\n",
        "  @section {\n",
        "    @header {\n",
        "      @p[Header logo @image(source: \"icon.png\", size: { height: 10pt }, alt: \"hdr-icon\")]\n",
        "    }\n",
        "    @image(source: \"wide.png\", size: { width: 2in }, alt: \"wide-png\", alignment: .center, keep_with_next: true)\n",
        "    @image(source: \"tall.jpg\", size: { height: 2in }, alt: \"tall-jpg\", alignment: .right)\n",
        "    Inline prose @image(source: \"icon.png\", size: { width: 12pt }, alt: \"prose-icon\") continues.\n",
        "    @p[Explicit @link(url: \"https://example.com\")[Click @image(source: \"icon.png\", size: { width: 12pt }, alt: \"link-icon\")] and note @footnote { @p[Foot @image(source: \"icon.png\", size: { height: 8pt }, alt: \"foot-icon\")] }]\n",
        "    @table(columns: [3in]) {\n",
        "      @row {\n",
        "        @cell[Cell @image(source: \"icon.png\", size: { width: 14pt }, alt: \"cell-icon\")]\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let first_bytes = Compiler::new()
        .build_with_assets(source, &V029Assets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let second_bytes = Compiler::new()
        .build_with_assets(source, &V029Assets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, second_bytes);

    let doc_xml = read_part(&first_bytes, "word/document.xml")?;
    // 400x200 PNG at width 2in (1,828,800 EMU) -> height 1in (914,400 EMU)
    assert!(
        doc_xml.contains("<wp:extent cx=\"1828800\" cy=\"914400\"/>"),
        "expected 2:1 PNG proportional extent: {doc_xml}"
    );
    // 300x600 JPEG at height 2in (1,828,800 EMU) -> width 1in (914,400 EMU)
    assert!(
        doc_xml.contains("<wp:extent cx=\"914400\" cy=\"1828800\"/>"),
        "expected 1:2 JPEG proportional extent: {doc_xml}"
    );
    // Block alignment & keep_with_next
    assert!(doc_xml.contains("<w:pPr><w:keepNext/><w:jc w:val=\"center\"/></w:pPr>"));
    assert!(doc_xml.contains("<w:pPr><w:jc w:val=\"right\"/></w:pPr>"));

    // Inline images in header and footnotes declare drawing namespaces and part-local relationships.
    let header_xml = read_part(&first_bytes, "word/header1.xml")?;
    let header_rels = read_part(&first_bytes, "word/_rels/header1.xml.rels")?;
    assert!(header_xml.contains(
        "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\""
    ));
    assert!(header_xml.contains("descr=\"hdr-icon\""));
    assert!(header_rels.contains("media/image"));

    let footnotes_xml = read_part(&first_bytes, "word/footnotes.xml")?;
    let footnotes_rels = read_part(&first_bytes, "word/_rels/footnotes.xml.rels")?;
    assert!(footnotes_xml.contains(
        "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\""
    ));
    assert!(footnotes_xml.contains("descr=\"foot-icon\""));
    assert!(footnotes_rels.contains("media/image"));

    // Every wp:docPr id in document.xml is unique.
    let mut doc_pr_ids = BTreeSet::new();
    for segment in doc_xml.split("<wp:docPr id=\"").skip(1) {
        let id = segment
            .split('"')
            .next()
            .expect("wp:docPr id attribute value");
        assert!(
            doc_pr_ids.insert(id.to_owned()),
            "duplicate wp:docPr id `{id}` in document.xml"
        );
    }
    assert_eq!(doc_pr_ids.len(), 5);

    validate_ooxml(&first_bytes)?;

    // Invalid image arguments & inline restrictions without writing.
    for (bad, code) in [
        (
            "@image(source: \"wide.png\", size: {}, alt: \"empty\")\n",
            DiagnosticCode::InvalidImageArgument,
        ),
        (
            "@image(source: \"wide.png\", size: { width: 1in }, alt: \"x\", alignment: .justified)\n",
            DiagnosticCode::InvalidImageArgument,
        ),
        (
            "@image(source: \"wide.png\", size: { width: 1in }, alt: \"x\", keep_with_next: \"yes\")\n",
            DiagnosticCode::InvalidImageArgument,
        ),
        (
            "@p[Inline @image(source: \"icon.png\", size: { width: 12pt }, alt: \"x\", alignment: .center)]\n",
            DiagnosticCode::UnsupportedImageArgument,
        ),
        (
            "@p[Inline @image(source: \"icon.png\", size: { width: 12pt }, alt: \"x\", keep_with_next: true)]\n",
            DiagnosticCode::UnsupportedImageArgument,
        ),
        (
            "@p[@ins(author: \"A\")[Bad @image(source: \"icon.png\", size: { width: 12pt }, alt: \"x\")]]\n",
            DiagnosticCode::UnsupportedRevisionContent,
        ),
        (
            "@image(source: \"extreme.png\", size: { width: 1000000000pt }, alt: \"overflow\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
    ] {
        assert_invalid_source(bad, code)?;
    }
    Ok(())
}
