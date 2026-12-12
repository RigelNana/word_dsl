use std::error::Error;
use std::io::{Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{AssetStore, Compiler, DiagnosticCode, InMemoryModuleLoader, InputValues};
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

fn build_with_loader(
    source: &str,
    loader: &InMemoryModuleLoader,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let inputs = InputValues::new();
    let bytes = Compiler::new()
        .build_with_modules(
            source,
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    Ok(bytes)
}

#[test]
fn section_prose_style_emits_byte_identical_docx_to_explicit_p_style() -> Result<(), Box<dyn Error>>
{
    let explicit_doc = concat!(
        "---\n",
        "style body_cn: paragraph {\n",
        "  font: { family: \"SimSun\", size: 12pt }\n",
        "  indentation: { first_line: 24pt }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section {\n",
        "    # 第一章 绪论\n",
        "    @p(style: styles.body_cn)[内窥镜检查可以直接观察消化道黏膜表面。]\n",
        "    @p(style: styles.body_cn)[内窥镜成像环境具有明显的近距离照明特点。]\n",
        "    @p(alignment: .center)[例外居中段落不套用首行缩进]\n",
        "  }\n",
        "}\n",
    );
    let prose_doc = concat!(
        "---\n",
        "style body_cn: paragraph {\n",
        "  font: { family: \"SimSun\", size: 12pt }\n",
        "  indentation: { first_line: 24pt }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section(prose_style: styles.body_cn) {\n",
        "    # 第一章 绪论\n",
        "\n",
        "    内窥镜检查可以直接观察消化道黏膜表面。\n",
        "\n",
        "    内窥镜成像环境具有明显的近距离照明特点。\n",
        "\n",
        "    @p(alignment: .center)[例外居中段落不套用首行缩进]\n",
        "  }\n",
        "}\n",
    );

    let loader = InMemoryModuleLoader::new();
    let explicit_bytes = build_with_loader(explicit_doc, &loader)?;
    let prose_bytes = build_with_loader(prose_doc, &loader)?;
    assert_eq!(
        explicit_bytes, prose_bytes,
        "`prose_style` bare Markdown prose must compile byte-for-byte identically to explicit `@p(style: ...)`"
    );
    validate_ooxml(&prose_bytes)?;
    Ok(())
}

#[test]
fn prose_style_scoping_inheritance_local_nesting_and_container_isolation()
-> Result<(), Box<dyn Error>> {
    let doc = concat!(
        "---\n",
        "style body_cn: paragraph { indentation: { first_line: 24pt } }\n",
        "style quote_cn: paragraph { indentation: { start: 24pt }, font: { italic: true } }\n",
        "style cell_note: paragraph { font: { size: 9pt } }\n",
        "settings {\n",
        "  prose_style: styles.body_cn\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section(prose_style: .none) {\n",
        "    封面裸段落不受全局样式影响。\n",
        "  }\n",
        "  @section {\n",
        "    @header {\n",
        "      页眉裸段落绝不继承正文缩进。\n",
        "    }\n",
        "    @footer {\n",
        "      页脚裸段落绝不继承正文缩进。\n",
        "    }\n",
        "    # 正文章节\n",
        "\n",
        "    继承自全局的正文段落@footnote { 脚注内裸段落不继承正文缩进。 }与@comment(author: \"审稿人\")[批注锚点]{ 批注正文不继承正文缩进。 }。\n",
        "\n",
        "    @prose(styles.quote_cn) {\n",
        "      局部引文第一段。\n",
        "\n",
        "      @prose(.none) {\n",
        "        局部清除为默认样式段落。\n",
        "      }\n",
        "\n",
        "      局部引文恢复第二段。\n",
        "    }\n",
        "\n",
        "    恢复继承全局正文样式。\n",
        "\n",
        "    @table(columns: [50%, 50%]) {\n",
        "      @row {\n",
        "        @cell {\n",
        "          表格单元格裸段落不继承正文缩进。\n",
        "        }\n",
        "        @cell {\n",
        "          @prose(style: styles.cell_note) {\n",
        "            表格内显式局部作用域生效。\n",
        "          }\n",
        "        }\n",
        "      }\n",
        "    }\n",
        "\n",
        "    @list(.unordered) {\n",
        "      @item {\n",
        "        多块列表项裸段落不继承正文缩进。\n",
        "      }\n",
        "    }\n",
        "\n",
        "    @textbox(width: 80mm, height: 30mm) {\n",
        "      文本框裸段落不继承正文缩进。\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let loader = InMemoryModuleLoader::new();
    let bytes1 = build_with_loader(doc, &loader)?;
    let bytes2 = build_with_loader(doc, &loader)?;
    assert_eq!(bytes1, bytes2, "output must be deterministic");
    validate_ooxml(&bytes1)?;

    // Check style IDs assigned in styles.xml (body_cn -> DslParagraphStyle1, quote_cn -> 2, cell_note -> 3)
    let styles_xml = read_zip_part(&bytes1, "word/styles.xml")?;
    assert!(styles_xml.contains("w:val=\"body_cn\""));
    assert!(styles_xml.contains("w:val=\"quote_cn\""));
    assert!(styles_xml.contains("w:val=\"cell_note\""));

    let doc_xml = read_zip_part(&bytes1, "word/document.xml")?;
    let header_xml = read_zip_part(&bytes1, "word/header1.xml")?;
    let footer_xml = read_zip_part(&bytes1, "word/footer1.xml")?;
    let footnote_xml = read_zip_part(&bytes1, "word/footnotes.xml")?;
    let comment_xml = read_zip_part(&bytes1, "word/comments.xml")?;

    // Main body paragraphs:
    assert!(
        doc_xml.contains(
            "<w:p><w:pPr><w:sectPr><w:type w:val=\"nextPage\"/></w:sectPr></w:pPr><w:r><w:t>封面裸段落不受全局样式影响。</w:t></w:r></w:p>"
        ),
        "section with `prose_style: .none` must not apply body_cn:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<w:pPr><w:pStyle w:val=\"DslParagraph1\"/></w:pPr><w:r><w:t>继承自全局的正文段落</w:t>"
        ),
        "inherited section body must apply body_cn:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains(
            "<w:pPr><w:pStyle w:val=\"DslParagraph2\"/></w:pPr><w:r><w:t>局部引文第一段。</w:t>"
        ),
        "@prose(styles.quote_cn) must apply quote_cn"
    );
    assert!(
        doc_xml.contains("<w:p><w:r><w:t>局部清除为默认样式段落。</w:t></w:r></w:p>"),
        "nested @prose(.none) must clear style"
    );
    assert!(
        doc_xml.contains(
            "<w:pPr><w:pStyle w:val=\"DslParagraph2\"/></w:pPr><w:r><w:t>局部引文恢复第二段。</w:t>"
        ),
        "exiting nested @prose(.none) must restore quote_cn"
    );
    assert!(
        doc_xml.contains("<w:pPr><w:pStyle w:val=\"DslParagraph1\"/></w:pPr><w:r><w:t>恢复继承全局正文样式。</w:t>"),
        "exiting @prose must restore section/settings body_cn"
    );

    // Container isolation checks:
    assert!(
        !header_xml.contains("DslParagraph1"),
        "header must NOT inherit body_cn"
    );
    assert!(
        !footer_xml.contains("DslParagraph1"),
        "footer must NOT inherit body_cn"
    );
    assert!(
        !footnote_xml.contains("DslParagraph1"),
        "footnote must NOT inherit body_cn"
    );
    assert!(
        !comment_xml.contains("DslParagraph1"),
        "comment body must NOT inherit body_cn"
    );
    assert!(
        doc_xml.contains("<w:p><w:r><w:t>表格单元格裸段落不继承正文缩进。</w:t></w:r></w:p>"),
        "table cell bare prose must NOT inherit body_cn"
    );
    assert!(
        doc_xml.contains("<w:pPr><w:pStyle w:val=\"DslParagraph3\"/></w:pPr><w:r><w:t>表格内显式局部作用域生效。</w:t>"),
        "explicit @prose inside table cell must apply cell_note"
    );
    assert!(
        !doc_xml.contains("DslParagraph1\"/><w:numPr"),
        "list item bare prose must NOT inherit body_cn"
    );
    assert!(
        doc_xml.contains("<w:p><w:r><w:t>文本框裸段落不继承正文缩进。</w:t></w:r></w:p>"),
        "textbox bare prose must NOT inherit body_cn"
    );

    // Note: `settings { prose_style: ... }` alone must NOT fabricate word/settings.xml!
    let minimal = "---\nstyle body_cn: paragraph { indentation: { first_line: 24pt } }\nsettings { prose_style: styles.body_cn }\n---\n单节裸正文。\n";
    let minimal_bytes = build_with_loader(minimal, &loader)?;
    validate_ooxml(&minimal_bytes)?;
    let archive = ZipArchive::new(Cursor::new(minimal_bytes.as_slice()))?;
    assert!(
        archive.file_names().all(|name| name != "word/settings.xml"),
        "settings.prose_style alone must not emit word/settings.xml"
    );
    let minimal_doc_xml = read_zip_part(&minimal_bytes, "word/document.xml")?;
    assert!(minimal_doc_xml.contains("<w:pStyle w:val=\"DslParagraph1\"/>"));
    Ok(())
}

#[test]
fn modular_template_chapter_section_flows_prose_style_into_included_chapters()
-> Result<(), Box<dyn Error>> {
    let tpl = concat!(
        "---\n",
        "style body_cn: paragraph { font: { family: \"SimSun\", size: 12pt }, indentation: { first_line: 24pt } }\n",
        "style quote_cn: paragraph { indentation: { start: 24pt } }\n",
        "component chapter_section() -> blocks {\n",
        "  @section(prose_style: styles.body_cn) {\n",
        "    @children\n",
        "  }\n",
        "}\n",
        "---\n",
    );
    let ch1 = concat!(
        "# 第 1 章 绪论\n",
        "\n",
        "纯 Markdown 第一段，零样板代码。\n",
        "\n",
        "@if true {\n",
        "  条件块内的裸段落同样继承正文样式。\n",
        "}\n",
        "\n",
        "@prose(tpl.styles.quote_cn) {\n",
        "  引文块内自动套用引文样式。\n",
        "}\n",
    );
    let main = concat!(
        "---\n",
        "import \"templates/tpl.wdsl\" as tpl\n",
        "---\n",
        "@document {\n",
        "  @tpl.chapter_section {\n",
        "    @include \"chapters/ch1.wdsl\"\n",
        "  }\n",
        "}\n",
    );

    let loader = InMemoryModuleLoader::new()
        .with_file("templates/tpl.wdsl", tpl)
        .with_file("chapters/ch1.wdsl", ch1);
    let bytes = build_with_loader(main, &loader)?;
    validate_ooxml(&bytes)?;
    let doc_xml = read_zip_part(&bytes, "word/document.xml")?;
    assert!(doc_xml.contains("<w:pPr><w:pStyle w:val=\"DslParagraph1\"/></w:pPr><w:r><w:t>纯 Markdown 第一段，零样板代码。</w:t>"));
    assert!(doc_xml.contains("<w:pPr><w:pStyle w:val=\"DslParagraph1\"/></w:pPr><w:r><w:t>条件块内的裸段落同样继承正文样式。</w:t>"));
    assert!(doc_xml.contains("<w:pPr><w:pStyle w:val=\"DslParagraph2\"/></w:pPr><w:r><w:t>引文块内自动套用引文样式。</w:t>"));
    Ok(())
}

#[test]
fn prose_style_diagnostics_reject_character_styles_unknown_styles_and_invalid_args() {
    // 1. Character style passed to section prose_style -> WrongStyleKind
    let diags = Compiler::new()
        .check("---\nstyle code: character { font: { bold: true } }\n---\n@section(prose_style: styles.code) { Hi }\n")
        .expect_err("character style must be rejected");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::WrongStyleKind)
    );

    // 2. Unknown style in settings.prose_style -> UnknownStyle
    let diags = Compiler::new()
        .check("---\nsettings { prose_style: styles.missing }\n---\nHi\n")
        .expect_err("unknown style in settings.prose_style must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::UnknownStyle)
    );

    // 3. Duplicate prose_style on @section -> DuplicateSectionArgument
    let diags = Compiler::new()
        .check("---\nstyle b: paragraph {}\n---\n@section(prose_style: styles.b, prose_style: .none) { Hi }\n")
        .expect_err("duplicate prose_style must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::DuplicateSectionArgument)
    );

    // 4. Empty @prose() -> InvalidParagraphArgument
    let diags = Compiler::new()
        .check("@prose() { Hi }\n")
        .expect_err("empty @prose() must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::InvalidParagraphArgument)
    );

    // 5. Character style in @prose(...) -> WrongStyleKind
    let diags = Compiler::new()
        .check("---\nstyle code: character { font: { italic: true } }\n---\n@prose(styles.code) { Hi }\n")
        .expect_err("character style in @prose must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::WrongStyleKind)
    );
}
