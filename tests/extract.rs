use std::error::Error;
use std::io::{Cursor, Write};
use std::process::Command;

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use tempfile::tempdir;
use word_dsl::{Compiler, ExtractError, ExtractOptions, Extractor, Formatter};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn compile_to_docx_bytes(source: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let compiler = Compiler::new();
    let mut bytes = Vec::new();
    compiler
        .build(source, Cursor::new(&mut bytes))
        .map_err(|err| format!("expected clean compile, got error: {err:?}"))?;
    Ok(bytes)
}

fn assert_ooxml_valid(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let errors = document.validate()?;
    assert!(
        errors.is_empty(),
        "expected OOXML-valid DOCX, got errors: {errors:?}"
    );
    Ok(())
}

#[test]
fn extract_round_trips_rich_word_dsl_template_and_recompiles_cleanly() -> Result<(), Box<dyn Error>>
{
    let source = r#"---
metadata {
  title: "University Thesis Template"
  author: ["Ada Lovelace"]
  language: "zh-CN"
}

settings {
  punctuation_compression: .compress
  punctuation_kerning: false
  east_asia_layout: true
  default_tab_stop: 21pt
  latin_language: "en-US"
  east_asia_language: "zh-CN"
  math: {
    font: "Cambria Math",
    break_binary: .before,
    break_binary_sub: .minus_minus,
    small_frac: false,
    display_defaults: true,
    left_margin: 0pt,
    right_margin: 0pt,
    default_alignment: .center_group,
    wrap_indent: 72pt,
    integral_limits: .sub_sup,
    nary_limits: .under_over,
  }
}

preset page_a4: page {
  size: .a4
  margin: { top: 28mm, right: 2.5cm, bottom: 28mm, left: 2.5cm }
  header_distance: 2cm
  footer_distance: 2cm
}

preset grid_thesis: doc_grid {
  type: .lines
  line_pitch: 20.1pt
  char_space: 4096
}

style word.styles.normal: paragraph {
  font: {
    family: {
      ascii: "Times New Roman",
      high_ansi: "Times New Roman",
      east_asia: "宋体",
      complex_script: "Times New Roman",
    },
    size: .五号,
    kerning: 1pt,
  }
  alignment: .justified
  widow_control: false
}

style word.styles.heading1: paragraph {
  font: {
    family: { ascii: "Times New Roman", high_ansi: "Times New Roman", east_asia: "黑体", complex_script: "Times New Roman" },
    size: .小二,
    bold: false,
  }
  alignment: .center
  spacing: { before_lines: 1.0, after_lines: 1.0, line: { exact: 22pt } }
  page_break_before: true
  keep_with_next: true
}

style word.styles.toc1: paragraph {
  font: { family: { east_asia: "黑体" }, size: .小四, all_caps: true }
  alignment: .left
  spacing: { before: 0pt, after: 0pt, line: { exact: 22pt } }
  tabs: [{ position: 446.55pt, alignment: .end, leader: .middle_dot }]
}

style body_cn: paragraph {
  based_on: word.styles.normal
  font: {
    family: { ascii: "Times New Roman", high_ansi: "Times New Roman", east_asia: "宋体", complex_script: "Times New Roman" },
    size: .小四,
  }
  alignment: .justified
  indentation: { first_line_chars: 2.0 }
  spacing: { before: 0pt, after: 0pt }
  snap_to_grid: true
}

style header_bar: paragraph {
  based_on: word.styles.normal
  font: { size: .五号 }
  alignment: .center
  snap_to_grid: false
  borders: {
    bottom: { style: .thick_thin_small_gap, size: 3pt, space: 1pt, color: #000000 },
  }
}

style footer_num: paragraph {
  based_on: word.styles.normal
  font: { size: .小五 }
  alignment: .center
  snap_to_grid: false
}

style code_inline: character {
  font: { family: "JetBrains Mono", size: 10pt, bold: true }
  color: #1F4E79
}
---

@document {
  @section(
    page: presets.page_a4,
    doc_grid: presets.grid_thesis,
    different_first_page: true,
  ) {
    @header(.first) {
      @p(style: styles.header_bar)[前置页眉]
    }
    @header(.default) {}
    @header(.even) {}
    @p(style: styles.body_cn)[封面与声明页。]
  }

  @section(
    page: presets.page_a4,
    doc_grid: presets.grid_thesis,
    break_type: .next_page,
    page_numbering: { format: .decimal, start: 1 },
  ) {
    @header(.default) {
      @p(style: styles.header_bar)[@word.style_ref(word.styles.heading1)]
    }
    @header(.even) {
      @p(style: styles.header_bar)[某大学本科生毕业论文@tab()@symbol(font: "Wingdings 2", char: "F052")]
    }
    @footer(.default) {
      @p(style: styles.footer_num)[@word.page() / @word.pages()]
    }
    @footer(.even) {
      @p(style: styles.footer_num)[@word.page()]
    }

    # 第一章 绪论

    @p(style: styles.body_cn)[正文内容含 @span(styles.code_inline)[关键字]。]
  }
}
"#;

    let original_docx = compile_to_docx_bytes(source)?;
    let outcome = Extractor::new(ExtractOptions::default()).extract_bytes(&original_docx)?;
    let extracted = outcome.source();

    // Canonical formatting idempotence check
    assert_eq!(extracted, Formatter::new().format(extracted));

    // Verify extracted settings, presets, built-in styles, custom styles, and header/footer fields
    assert!(extracted.contains("punctuation_compression: .compress"));
    assert!(extracted.contains("punctuation_kerning: false"));
    assert!(extracted.contains("east_asia_layout: true"));
    assert!(extracted.contains("default_tab_stop: 21pt"));
    assert!(extracted.contains("font: \"Cambria Math\""));
    assert!(extracted.contains("default_alignment: .center_group"));
    assert!(extracted.contains("preset page_default: page"));
    assert!(extracted.contains("size: .a4"));
    assert!(extracted.contains("header_distance: 2cm"));
    assert!(extracted.contains("preset grid_default: doc_grid"));
    assert!(extracted.contains("line_pitch: 20.1pt"));
    assert!(extracted.contains("char_space: 4096"));
    assert!(extracted.contains("style word.styles.normal: paragraph"));
    assert!(extracted.contains("style word.styles.heading1: paragraph"));
    assert!(extracted.contains("style word.styles.toc1: paragraph"));
    assert!(extracted.contains("size: .小四"));
    assert!(extracted.contains("leader: .middle_dot"));
    assert!(extracted.contains("style: .thick_thin_small_gap"));
    assert!(extracted.contains("style code_inline: character"));
    assert!(extracted.contains("@word.style_ref(word.styles.heading1)"));
    assert!(extracted.contains("@word.page()"));
    assert!(extracted.contains("@word.pages()"));
    assert!(extracted.contains("@tab()"));
    assert!(extracted.contains("@symbol(font: \"Wingdings 2\", char: \"F052\")"));

    // Section 1 and Section 2 share one deduplicated page preset and one doc_grid preset
    assert_eq!(outcome.stats().page_presets, 1);
    assert_eq!(outcome.stats().doc_grid_presets, 1);
    assert_eq!(outcome.stats().sections, 2);

    // Re-compile extracted scaffold and validate OOXML schema!
    let recompiled = compile_to_docx_bytes(extracted)?;
    assert_ooxml_valid(&recompiled)?;

    // Template-only mode omits `@document`
    let tpl_only = Extractor::new(ExtractOptions {
        template_only: true,
        ..ExtractOptions::default()
    })
    .extract_bytes(&original_docx)?;
    assert!(!tpl_only.source().contains("@document"));
    assert!(tpl_only.source().contains("preset page_default: page"));
    assert!(
        tpl_only
            .source()
            .contains("style word.styles.normal: paragraph")
    );

    Ok(())
}

fn build_synthetic_wps_docx() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut buf = Vec::new();
    let mut zip = ZipWriter::new(Cursor::new(&mut buf));
    let opts = SimpleFileOptions::default();

    zip.start_file("docProps/core.xml", opts)?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>Official School Template</dc:title>
  <dc:creator>Academic Office</dc:creator>
  <dc:language>zh-CN</dc:language>
</cp:coreProperties>"#,
    )?;

    zip.start_file("word/settings.xml", opts)?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:defaultTabStop w:val="420"/>
  <w:evenAndOddHeaders/>
  <w:noPunctuationKerning w:val="1"/>
  <w:characterSpacingControl w:val="compressPunctuation"/>
  <w:compat><w:useFELayout/></w:compat>
  <w:themeFontLang w:val="en-US" w:eastAsia="zh-CN"/>
</w:settings>"#,
    )?;

    zip.start_file("word/styles.xml", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsia="宋体" w:cs="Times New Roman"/>
        <w:sz w:val="21"/>
      </w:rPr>
    </w:rPrDefault>
  </w:docDefaults>
  <w:style w:type="paragraph" w:default="1" w:styleId="1">
    <w:name w:val="Normal"/>
    <w:pPr><w:widowControl w:val="0"/><w:jc w:val="both"/></w:pPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="2">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="1"/>
    <w:pPr><w:keepNext/><w:outlineLvl w:val="0"/><w:jc w:val="center"/></w:pPr>
    <w:rPr><w:rFonts w:eastAsia="黑体"/><w:sz w:val="36"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="16">
    <w:name w:val="header"/>
    <w:basedOn w:val="1"/>
    <w:pPr>
      <w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="000000"/></w:pBdr>
      <w:jc w:val="center"/>
    </w:pPr>
    <w:rPr><w:sz w:val="18"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="30">
    <w:name w:val="MidParent"/>
    <w:basedOn w:val="1"/>
    <w:pPr><w:spacing w:line="440" w:lineRule="exact"/></w:pPr>
    <w:rPr><w:sz w:val="24"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="35">
    <w:name w:val="论文正文"/>
    <w:basedOn w:val="30"/>
    <w:pPr>
      <w:ind w:left="0" w:right="0" w:firstLine="480" w:firstLineChars="200"/>
      <w:tabs><w:tab w:val="right" w:pos="8931" w:leader="middleDot"/></w:tabs>
    </w:pPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="99">
    <w:name w:val="UnusedGarbageStyle"/>
    <w:basedOn w:val="1"/>
    <w:rPr><w:color w:val="FF0000"/></w:rPr>
  </w:style>
</w:styles>"#
            .as_bytes(),
    )?;

    zip.start_file("word/_rels/document.xml.rels", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header2.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
</Relationships>"#
            .as_bytes(),
    )?;

    // Blank unlinked header with `val="none" sz="0"` border (common WPS pattern)
    zip.start_file("word/header1.xml", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p><w:pPr><w:pStyle w:val="16"/><w:pBdr><w:bottom w:val="none" w:sz="0" w:space="1" w:color="auto"/></w:pBdr></w:pPr></w:p>
</w:hdr>"#
            .as_bytes(),
    )?;

    // Header with complex STYLEREF field referencing Chinese "标题 1"
    zip.start_file("word/header2.xml", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:pPr><w:pStyle w:val="16"/></w:pPr>
    <w:r><w:fldChar w:fldCharType="begin"/></w:r>
    <w:r><w:instrText xml:space="preserve"> STYLEREF "标题 1" \* MERGEFORMAT </w:instrText></w:r>
    <w:r><w:fldChar w:fldCharType="separate"/></w:r>
    <w:r><w:t>第一章 绪论</w:t></w:r>
    <w:r><w:fldChar w:fldCharType="end"/></w:r>
  </w:p>
</w:hdr>"#
            .as_bytes(),
    )?;

    // Footer with Word gallery textbox wrapping a simple PAGE field
    zip.start_file("word/footer1.xml", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:r>
      <w:pict>
        <w:txbxContent>
          <w:p>
            <w:pPr><w:jc w:val="center"/></w:pPr>
            <w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple>
          </w:p>
        </w:txbxContent>
      </w:pict>
    </w:r>
  </w:p>
</w:ftr>"#
            .as_bytes(),
    )?;

    zip.start_file("word/document.xml", opts)?;
    zip.write_all(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <w:body>
    <w:p>
      <w:pPr>
        <w:sectPr>
          <w:headerReference w:type="first" r:id="rId1"/>
          <w:headerReference w:type="default" r:id="rId2"/>
          <w:pgSz w:w="11907" w:h="16840"/>
          <w:pgMar w:top="1588" w:right="1418" w:bottom="1588" w:left="1418" w:header="1134" w:footer="1134" w:gutter="0"/>
          <w:titlePg/>
          <w:docGrid w:type="lines" w:linePitch="402" w:charSpace="4096"/>
        </w:sectPr>
      </w:pPr>
    </w:p>
    <w:p><w:pPr><w:pStyle w:val="2"/></w:pPr><w:r><w:t>第一章 绪论</w:t></w:r></w:p>
    <w:p><w:pPr><w:pStyle w:val="35"/></w:pPr><w:r><w:t>论文正文段落。</w:t></w:r></w:p>
    <w:sectPr>
      <w:headerReference w:type="default" r:id="rId2"/>
      <w:footerReference w:type="default" r:id="rId3"/>
      <w:pgSz w:w="11907" w:h="16840"/>
      <w:pgMar w:top="1588" w:right="1418" w:bottom="1588" w:left="1418" w:header="1134" w:footer="1134" w:gutter="0"/>
      <w:pgNumType w:fmt="decimal" w:start="1"/>
      <w:docGrid w:type="lines" w:linePitch="402" w:charSpace="4096"/>
    </w:sectPr>
  </w:body>
</w:document>"#
            .as_bytes(),
    )?;

    zip.finish()?;
    Ok(buf)
}

#[test]
fn extract_handles_real_word_wps_xml_quirks_and_compiles_cleanly() -> Result<(), Box<dyn Error>> {
    let docx = build_synthetic_wps_docx()?;
    let outcome = Extractor::new(ExtractOptions::default()).extract_bytes(&docx)?;
    let src = outcome.source();

    // Numeric styleIds mapped to built-ins + semantic Chinese slug `body_thesis`
    assert!(src.contains("style word.styles.normal: paragraph"));
    assert!(src.contains("style word.styles.heading1: paragraph"));
    assert!(src.contains("style body_thesis: paragraph"));
    // Inherited MidParent's exact 22pt line spacing and 小四 font size flattened into body_thesis!
    assert!(src.contains("exact: 22pt"));
    assert!(src.contains("first_line_chars: 2.0"));
    assert!(!src.contains("first_line: 24pt"));
    // Unused style omitted by default
    assert!(!src.contains("unusedgarbagestyle"));
    assert!(outcome.stats().omitted_unused_styles >= 1);
    // Blank header1 collapsed cleanly to `@header(.first) {}`
    assert!(src.contains("@header(.first) {}"));
    // Complex STYLEREF and textbox-wrapped PAGE field extracted cleanly
    assert!(src.contains("@word.style_ref(word.styles.heading1)"));
    assert!(src.contains("@word.page()"));
    // Section 2 (without titlePg) does NOT leak `different_first_page: true`
    assert_eq!(src.matches("different_first_page: true").count(), 1);

    // Recompile and schema-validate!
    let recompiled = compile_to_docx_bytes(src)?;
    assert_ooxml_valid(&recompiled)?;

    // `--all-styles` includes unused styles
    let all = Extractor::new(ExtractOptions {
        all_styles: true,
        ..ExtractOptions::default()
    })
    .extract_bytes(&docx)?;
    assert!(all.source().contains("unusedgarbagestyle"));
    let recompiled_all = compile_to_docx_bytes(all.source())?;
    assert_ooxml_valid(&recompiled_all)?;

    // `--no-chinese-sizes` emits numeric pt sizes instead of `.小四`
    let numeric = Extractor::new(ExtractOptions {
        no_chinese_sizes: true,
        ..ExtractOptions::default()
    })
    .extract_bytes(&docx)?;
    assert!(!numeric.source().contains(".小四"));
    assert!(numeric.source().contains("size: 12pt"));

    Ok(())
}

#[test]
fn extract_reports_clear_errors_for_invalid_archives() {
    let err = Extractor::new(ExtractOptions::default())
        .extract_bytes(b"not a zip file")
        .expect_err("invalid zip must return error");
    assert!(matches!(err, ExtractError::InvalidArchive(_)));

    let mut buf = Vec::new();
    {
        let mut zip = ZipWriter::new(Cursor::new(&mut buf));
        zip.start_file("dummy.txt", SimpleFileOptions::default())
            .expect("zip file");
        zip.write_all(b"hi").expect("write");
        zip.finish().expect("finish");
    }
    let err = Extractor::new(ExtractOptions::default())
        .extract_bytes(&buf)
        .expect_err("missing document.xml must fail");
    assert!(matches!(
        err,
        ExtractError::MissingPart("word/document.xml")
    ));
}

#[test]
fn extract_cli_supports_scaffold_alias_stdout_and_json() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let docx_path = dir.path().join("template.docx");
    let out_wdsl = dir.path().join("out.wdsl");
    let docx = build_synthetic_wps_docx()?;
    std::fs::write(&docx_path, &docx)?;

    let bin = env!("CARGO_BIN_EXE_word-dsl");

    // 1. `word-dsl extract` with `-o` and `--format json`
    let status = Command::new(bin)
        .args(["extract", "--format", "json"])
        .arg(&docx_path)
        .arg("-o")
        .arg(&out_wdsl)
        .output()?;
    assert!(
        status.status.success(),
        "extract failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&status.stdout)?;
    assert_eq!(json["ok"], true);
    assert_eq!(json["stats"]["page_presets"], 1);
    assert!(out_wdsl.exists());

    // 2. `word-dsl scaffold --stdout --template-only`
    let scaffold = Command::new(bin)
        .args(["scaffold", "--stdout", "--template-only"])
        .arg(&docx_path)
        .output()?;
    assert!(
        scaffold.status.success(),
        "scaffold failed: {}",
        String::from_utf8_lossy(&scaffold.stderr)
    );
    let stdout_text = String::from_utf8(scaffold.stdout)?;
    assert!(stdout_text.contains("style word.styles.normal: paragraph"));
    assert!(!stdout_text.contains("@document"));

    // 3. Extracted file compiles cleanly via `word-dsl check`
    let check = Command::new(bin).args(["check"]).arg(&out_wdsl).output()?;
    assert!(
        check.status.success(),
        "check on extracted scaffold failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    Ok(())
}
