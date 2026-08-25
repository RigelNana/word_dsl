use std::error::Error;
use std::fmt::Write as _;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use quick_xml::Reader;
use quick_xml::events::Event;
use word_dsl::{
    AssetStore, BuildError, Compiler, DiagnosticCode, Emitter, PackagePlan, Paragraph, SourceFile,
    Text, WordDocument,
};
use zip::ZipArchive;

const TEST_PNG: &[u8] = include_bytes!("assets/pixel.png");
const TEST_JPEG: &[u8] = include_bytes!("assets/pixel.jpg");

#[test]
fn compiler_matches_the_hand_built_lir_and_is_deterministic() -> Result<(), Box<dyn Error>> {
    let source = "document {\n  paragraph [Hello, & Word <1>.]\n}\n";
    let compiler = Compiler::new();

    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml",]
    );
    let first_bytes = first.into_output().into_inner();
    let second_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, second_bytes);

    let text = Text::new("Hello, & Word <1>.")?;
    let document = WordDocument::new().with_paragraph(Paragraph::new(text));
    let package = PackagePlan::new(document);
    let hand_built_bytes = Emitter::new(Cursor::new(Vec::new()))
        .emit(&package)?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, hand_built_bytes);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn metadata_emits_deterministic_schema_valid_core_properties() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "metadata {\n",
        "  title: \"季度 & 销售报告\"\n",
        "  author: [\"销售部\", \"财务部\"]\n",
        "  language: \"zh-CN\"\n",
        "}\n",
        "document { paragraph [Metadata contract] }\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "docProps/core.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    assert_eq!(
        zip_entry_text(&first_bytes, "docProps/core.xml")?,
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">"#,
            "<dc:title>季度 &amp; 销售报告</dc:title>",
            "<dc:creator>销售部; 财务部</dc:creator>",
            "<dc:language>zh-CN</dc:language>",
            "</cp:coreProperties>",
        )
    );
    assert!(zip_entry_text(&first_bytes, "_rels/.rels")?.contains(concat!(
        r#"Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" "#,
        r#"Target="docProps/core.xml""#,
    )));
    assert!(
        zip_entry_text(&first_bytes, "[Content_Types].xml")?.contains(concat!(
            r#"PartName="/docProps/core.xml" "#,
            r#"ContentType="application/vnd.openxmlformats-package.core-properties+xml""#,
        ))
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
fn invalid_metadata_reports_all_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases: [(&str, &[DiagnosticCode]); 2] = [
        (
            concat!(
                "metadata {\n",
                "  title: 1\n",
                "  title: \"duplicate\"\n",
                "  author: []\n",
                "  language: \"not_a_tag\"\n",
                "  company: \"unsupported\"\n",
                "}\n",
                "paragraph [Must not emit]\n",
            ),
            &[
                DiagnosticCode::InvalidMetadataProperty,
                DiagnosticCode::DuplicateMetadataProperty,
                DiagnosticCode::InvalidMetadataProperty,
                DiagnosticCode::InvalidMetadataProperty,
                DiagnosticCode::UnsupportedMetadataProperty,
            ],
        ),
        (
            concat!(
                "metadata { title: \"first\" }\n",
                "metadata { title: \"second\" }\n",
                "paragraph [Must not emit]\n",
            ),
            &[DiagnosticCode::DuplicateMetadata],
        ),
    ];

    for (source, expected_codes) in cases {
        let sentinel = b"untouched destination".to_vec();
        let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid metadata compiled successfully: {source:?}"
                ))
                .into());
            }
        };
        assert_eq!(
            failure
                .diagnostics()
                .iter()
                .map(|diagnostic| diagnostic.code())
                .collect::<Vec<_>>(),
            expected_codes,
        );
        assert_eq!(failure.into_output().into_inner(), sentinel);
    }
    Ok(())
}

#[test]
fn syntax_errors_leave_the_destination_empty() -> Result<(), Box<dyn Error>> {
    let source = "document {\n  paragraph [Hello\n}";
    let result = Compiler::new().build(source, Cursor::new(Vec::new()));
    let failure = match result {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("invalid source compiled successfully").into()),
    };

    assert_eq!(failure.diagnostics().len(), 2);
    assert_eq!(
        failure.diagnostics()[0].code(),
        DiagnosticCode::ExpectedSyntax
    );
    assert_eq!(failure.diagnostics()[0].message(), "expected `]`");
    assert_eq!(failure.diagnostics()[1].message(), "expected `}`");
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

#[test]
fn invalid_xml_text_reports_its_exact_span_without_writing() -> Result<(), Box<dyn Error>> {
    let source = "首行\nA\u{0}B";
    let result = Compiler::new().build(source, Cursor::new(Vec::new()));
    let failure = match result {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("invalid XML text compiled successfully").into()),
    };

    assert_eq!(failure.diagnostics().len(), 1);
    let diagnostic = &failure.diagnostics()[0];
    assert_eq!(diagnostic.code(), DiagnosticCode::InvalidXmlCharacter);
    let expected_start = source
        .find('\u{0}')
        .ok_or_else(|| io::Error::other("test source has no NUL"))? as u32;
    assert_eq!(diagnostic.primary_span().start(), expected_start);
    assert_eq!(diagnostic.primary_span().end(), expected_start + 1);
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

#[test]
fn source_file_maps_crlf_and_unicode_without_splitting_utf8() -> Result<(), Box<dyn Error>> {
    let source = SourceFile::new("α\r\n中x")
        .ok_or_else(|| io::Error::other("small source exceeded the offset limit"))?;

    let start = source
        .line_column(0)
        .ok_or_else(|| io::Error::other("source start was not mapped"))?;
    assert_eq!((start.line(), start.column()), (1, 1));
    let after_alpha = source
        .line_column(2)
        .ok_or_else(|| io::Error::other("character boundary was not mapped"))?;
    assert_eq!((after_alpha.line(), after_alpha.column()), (1, 2));
    let between_crlf = source
        .line_column(3)
        .ok_or_else(|| io::Error::other("CRLF boundary was not mapped"))?;
    assert_eq!((between_crlf.line(), between_crlf.column()), (2, 1));
    let after_crlf = source
        .line_column(4)
        .ok_or_else(|| io::Error::other("line start was not mapped"))?;
    assert_eq!((after_crlf.line(), after_crlf.column()), (2, 1));
    let after_cjk = source
        .line_column(7)
        .ok_or_else(|| io::Error::other("CJK boundary was not mapped"))?;
    assert_eq!((after_cjk.line(), after_cjk.column()), (2, 2));
    assert!(source.line_column(5).is_none());
    Ok(())
}

#[test]
fn implicit_and_explicit_documents_emit_identical_docx() -> Result<(), Box<dyn Error>> {
    let explicit = CompiledDocx::compile("document {\n  paragraph [相同内容]\n}\n")?;
    let implicit = CompiledDocx::compile("paragraph [相同内容]\n")?;

    assert_eq!(explicit.bytes(), implicit.bytes());
    Ok(())
}

#[test]
fn prose_desugaring_obeys_line_shape_escape_and_comment_rules() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "第一行正文\n",
        "第二行正文\n",
        "\n",
        "paragraph [显式段落。]\n",
        "\n",
        "paragraph\n",
        "for sale in 2026 is ordinary prose.\n",
        "\n",
        "\\paragraph [这一整行作为普通文字输出。]\n",
        "\n",
        "上半句\n",
        "// 独立注释不输出\n",
        "下半句\n",
        "\n",
        "正文 // 中间双斜线保留\n",
    );
    let compiled = CompiledDocx::compile(source)?;

    assert_eq!(
        compiled.paragraph_texts()?,
        [
            "第一行正文 第二行正文",
            "显式段落。",
            "paragraph for sale in 2026 is ordinary prose.",
            "paragraph [这一整行作为普通文字输出。]",
            "上半句 下半句",
            "正文 // 中间双斜线保留",
        ]
    );
    assert!(!compiled.main_document_xml().contains("独立注释不输出"));
    assert!(!compiled.main_document_xml().contains("\\paragraph"));

    let mut document = WordprocessingDocument::new(Cursor::new(compiled.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn inline_sugar_emits_normalized_runs_and_is_deterministic() -> Result<(), Box<dyn Error>> {
    let source = "普通文本，**粗体**，*斜体*，以及 **粗体中的 *斜体***。";
    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;

    assert_eq!(first.bytes(), second.bytes());
    assert_eq!(
        first.runs()?,
        [
            ObservedRun {
                text: "普通文本，".to_owned(),
                bold: false,
                italic: false,
                preserves_space: false,
            },
            ObservedRun {
                text: "粗体".to_owned(),
                bold: true,
                italic: false,
                preserves_space: false,
            },
            ObservedRun {
                text: "，".to_owned(),
                bold: false,
                italic: false,
                preserves_space: false,
            },
            ObservedRun {
                text: "斜体".to_owned(),
                bold: false,
                italic: true,
                preserves_space: false,
            },
            ObservedRun {
                text: "，以及 ".to_owned(),
                bold: false,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "粗体中的 ".to_owned(),
                bold: true,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "斜体".to_owned(),
                bold: true,
                italic: true,
                preserves_space: false,
            },
            ObservedRun {
                text: "。".to_owned(),
                bold: false,
                italic: false,
                preserves_space: false,
            },
        ]
    );

    let mut document = WordprocessingDocument::new(Cursor::new(first.bytes().to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn redundant_nested_formatting_merges_adjacent_runs() -> Result<(), Box<dyn Error>> {
    let compiled = CompiledDocx::compile("paragraph [**a **b** c**]")?;

    assert_eq!(
        compiled.runs()?,
        [ObservedRun {
            text: "a b c".to_owned(),
            bold: true,
            italic: false,
            preserves_space: false,
        }]
    );
    Ok(())
}

#[test]
fn incomplete_and_intraword_asterisks_remain_literal_text() -> Result<(), Box<dyn Error>> {
    let compiled = CompiledDocx::compile("2 * 3 * 4\n\n不平衡 **粗体\n\nword*inside*word\n")?;

    assert_eq!(
        compiled.paragraph_texts()?,
        ["2 * 3 * 4", "不平衡 **粗体", "word*inside*word"]
    );
    assert!(compiled.runs()?.iter().all(|run| !run.bold && !run.italic));
    Ok(())
}

#[test]
fn invalid_xml_inside_inline_style_maps_to_its_source_byte() -> Result<(), Box<dyn Error>> {
    let source = "普通 **A\u{0}B**";
    let result = Compiler::new().build(source, Cursor::new(Vec::new()));
    let failure = match result {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => {
            return Err(io::Error::other("invalid inline XML text compiled successfully").into());
        }
    };

    assert_eq!(failure.diagnostics().len(), 1);
    let diagnostic = &failure.diagnostics()[0];
    assert_eq!(diagnostic.code(), DiagnosticCode::InvalidXmlCharacter);
    let expected_start = source
        .find('\u{0}')
        .ok_or_else(|| io::Error::other("test source has no NUL"))? as u32;
    assert_eq!(
        (
            diagnostic.primary_span().start(),
            diagnostic.primary_span().end()
        ),
        (expected_start, expected_start + 1)
    );
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

#[test]
fn heading_forms_emit_identical_deterministic_valid_packages() -> Result<(), Box<dyn Error>> {
    let compiler = Compiler::new();
    let markdown = compiler.build("# Same heading\n", Cursor::new(Vec::new()))?;
    assert_eq!(
        markdown.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
        ]
    );
    let markdown_bytes = markdown.into_output().into_inner();
    let repeated_bytes = compiler
        .build("# Same heading\n", Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let explicit_bytes = compiler
        .build(
            "heading(level: 1) [Same heading]\n",
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    assert_eq!(markdown_bytes, repeated_bytes);
    assert_eq!(markdown_bytes, explicit_bytes);

    let document_xml = zip_entry_text(&markdown_bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:pStyle w:val=\"Heading1\"/>"));
    assert!(document_xml.contains("<w:outlineLvl w:val=\"0\"/>"));
    assert!(document_xml.contains("<w:keepNext/><w:keepLines/>"));

    let styles_xml = zip_entry_text(&markdown_bytes, "word/styles.xml")?;
    assert!(
        styles_xml.contains("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">")
    );
    assert!(styles_xml.contains("<w:style w:type=\"paragraph\" w:styleId=\"Heading1\">"));
    assert!(styles_xml.contains("<w:style w:type=\"paragraph\" w:styleId=\"Heading9\">"));
    assert!(styles_xml.contains("<w:basedOn w:val=\"Normal\"/>"));
    assert!(styles_xml.contains("<w:next w:val=\"Normal\"/>"));
    assert!(styles_xml.contains("<w:qFormat/>"));
    assert!(styles_xml.contains("<w:outlineLvl w:val=\"8\"/>"));

    let relationships_xml = zip_entry_text(&markdown_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships_xml.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\""
    ));
    assert!(relationships_xml.contains("Target=\"styles.xml\""));

    let content_types_xml = zip_entry_text(&markdown_bytes, "[Content_Types].xml")?;
    assert!(content_types_xml.contains(
        "PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\""
    ));

    let mut document = WordprocessingDocument::new(Cursor::new(markdown_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn heading_inline_styles_and_level_nine_survive_to_word_xml() -> Result<(), Box<dyn Error>> {
    let compiled =
        CompiledDocx::compile("## 包含 **粗体** 和 *斜体*\nheading(level: 9) [最深标题]\n")?;

    assert!(
        compiled
            .main_document_xml()
            .contains("<w:pStyle w:val=\"Heading2\"/>")
    );
    assert!(
        compiled
            .main_document_xml()
            .contains("<w:pStyle w:val=\"Heading9\"/>")
    );
    assert!(
        compiled
            .main_document_xml()
            .contains("<w:outlineLvl w:val=\"8\"/>")
    );
    assert_eq!(
        compiled.runs()?,
        [
            ObservedRun {
                text: "包含 ".to_owned(),
                bold: false,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "粗体".to_owned(),
                bold: true,
                italic: false,
                preserves_space: false,
            },
            ObservedRun {
                text: " 和 ".to_owned(),
                bold: false,
                italic: false,
                preserves_space: true,
            },
            ObservedRun {
                text: "斜体".to_owned(),
                bold: false,
                italic: true,
                preserves_space: false,
            },
            ObservedRun {
                text: "最深标题".to_owned(),
                bold: false,
                italic: false,
                preserves_space: false,
            },
        ]
    );
    Ok(())
}

#[test]
fn hash_boundaries_and_escape_remain_plain_prose_without_styles_part() -> Result<(), Box<dyn Error>>
{
    let compiled = CompiledDocx::compile("#not_heading\n\\# forced prose\n####### seven hashes\n")?;

    assert_eq!(
        compiled.paragraph_texts()?,
        ["#not_heading # forced prose ####### seven hashes"]
    );
    assert!(!compiled.main_document_xml().contains("<w:pPr>"));
    let mut archive = ZipArchive::new(Cursor::new(compiled.bytes()))?;
    assert!(archive.by_name("word/styles.xml").is_err());
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    Ok(())
}

#[test]
fn list_forms_emit_identical_deterministic_valid_packages() -> Result<(), Box<dyn Error>> {
    let markdown = concat!(
        "- first\n",
        "- **bold** and *italic*\n",
        "3. third\n",
        "1. fourth\n",
    );
    let explicit = concat!(
        "list(kind: unordered) {\n",
        "  item [first]\n",
        "  item [**bold** and *italic*]\n",
        "}\n",
        "list(kind: ordered, start: 3) {\n",
        "  item [third]\n",
        "  item [fourth]\n",
        "}\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build(markdown, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/numbering.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(markdown, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let explicit_bytes = compiler
        .build(explicit, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);
    assert_eq!(first_bytes, explicit_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(document_xml.matches("<w:numPr>").count(), 4);
    assert_eq!(document_xml.matches("<w:numId w:val=\"1\"/>").count(), 2);
    assert_eq!(document_xml.matches("<w:numId w:val=\"2\"/>").count(), 2);
    assert!(
        document_xml.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>")
    );
    assert!(document_xml.contains("<w:rPr><w:b/></w:rPr><w:t>bold</w:t>"));
    assert!(document_xml.contains("<w:rPr><w:i/></w:rPr><w:t>italic</w:t>"));

    let numbering_xml = zip_entry_text(&first_bytes, "word/numbering.xml")?;
    let bullet = numbering_xml
        .find("<w:abstractNum w:abstractNumId=\"0\">")
        .expect("bullet abstract definition");
    let decimal = numbering_xml
        .find("<w:abstractNum w:abstractNumId=\"1\">")
        .expect("decimal abstract definition");
    let first_instance = numbering_xml
        .find("<w:num w:numId=\"1\">")
        .expect("first numbering instance");
    assert!(bullet < decimal && decimal < first_instance);
    assert!(numbering_xml[bullet..decimal].contains("<w:numFmt w:val=\"bullet\"/>"));
    assert!(numbering_xml[decimal..first_instance].contains("<w:numFmt w:val=\"decimal\"/>"));
    assert!(numbering_xml.contains(
        "<w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"3\"/></w:lvlOverride></w:num>"
    ));

    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships_xml.contains(
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\""
    ));
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert!(content_types_xml.contains(
        "PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\""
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
fn independent_ordered_lists_use_distinct_numbering_instances() -> Result<(), Box<dyn Error>> {
    let compiled =
        CompiledDocx::compile("1. first\n1. second\n\nparagraph [break]\n\n1. third\n1. fourth\n")?;
    let document_xml = compiled.main_document_xml();
    assert_eq!(document_xml.matches("<w:numId w:val=\"1\"/>").count(), 2);
    assert_eq!(document_xml.matches("<w:numId w:val=\"2\"/>").count(), 2);

    let numbering_xml = zip_entry_text(compiled.bytes(), "word/numbering.xml")?;
    assert_eq!(numbering_xml.matches("<w:abstractNum ").count(), 1);
    assert_eq!(numbering_xml.matches("<w:num w:numId=").count(), 2);
    Ok(())
}

#[test]
fn incomplete_and_escaped_list_markers_emit_plain_prose_without_numbering()
-> Result<(), Box<dyn Error>> {
    let compiled = CompiledDocx::compile("-not a list\n1.not a list\n\\- forced prose\n")?;

    assert_eq!(
        compiled.paragraph_texts()?,
        ["-not a list 1.not a list - forced prose"]
    );
    assert!(!compiled.main_document_xml().contains("<w:numPr>"));
    let mut archive = ZipArchive::new(Cursor::new(compiled.bytes()))?;
    assert!(archive.by_name("word/numbering.xml").is_err());
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    Ok(())
}

#[test]
fn empty_and_invalid_lists_never_write_output() -> Result<(), Box<dyn Error>> {
    for source in ["- \n", "list(kind: ordered) {\n  item []\n}\n"] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("empty list item compiled successfully").into()),
        };
        assert_eq!(failure.diagnostics().len(), 1);
        assert_eq!(
            failure.diagnostics()[0].code(),
            DiagnosticCode::ExpectedSyntax
        );
        assert_eq!(
            failure.diagnostics()[0].message(),
            "expected inline content"
        );
        assert!(failure.into_output().into_inner().is_empty());
    }

    for (source, literal) in [
        ("0. zero\n", "0"),
        ("2147483648. overflow\n", "2147483648"),
        ("999999999999999999999. overflow\n", "999999999999999999999"),
        ("list(kind: ordered, start: 0) {\n  item [zero]\n}\n", "0"),
    ] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other("invalid list start compiled successfully").into());
            }
        };
        assert_eq!(failure.diagnostics().len(), 1);
        let diagnostic = &failure.diagnostics()[0];
        assert_eq!(diagnostic.code(), DiagnosticCode::InvalidListStart);
        assert_eq!(
            diagnostic.message(),
            format!("ordered list start must be from 1 through 2147483647, found `{literal}`")
        );
        let expected_start = source.find(literal).expect("source has list start") as u32;
        assert_eq!(
            (
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end()
            ),
            (
                expected_start,
                expected_start + u32::try_from(literal.len())?
            )
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn empty_and_invalid_headings_never_write_output() -> Result<(), Box<dyn Error>> {
    for source in ["# \n", "heading(level: 1) []\n"] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => return Err(io::Error::other("empty heading compiled successfully").into()),
        };
        assert_eq!(failure.diagnostics().len(), 1);
        assert_eq!(
            failure.diagnostics()[0].code(),
            DiagnosticCode::ExpectedSyntax
        );
        assert_eq!(
            failure.diagnostics()[0].message(),
            "expected inline content"
        );
        assert!(failure.into_output().into_inner().is_empty());
    }

    for (source, literal) in [
        ("heading(level: 0) [zero]\n", "0"),
        ("heading(level: 10) [ten]\n", "10"),
        ("heading(level: 999999) [large]\n", "999999"),
    ] {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other("invalid heading level compiled successfully").into());
            }
        };
        assert_eq!(failure.diagnostics().len(), 1);
        let diagnostic = &failure.diagnostics()[0];
        assert_eq!(diagnostic.code(), DiagnosticCode::InvalidHeadingLevel);
        assert_eq!(
            diagnostic.message(),
            format!("heading level must be from 1 through 9, found `{literal}`")
        );
        let expected_start = source.find(literal).expect("source has level") as u32;
        assert_eq!(
            (
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end()
            ),
            (
                expected_start,
                expected_start + u32::try_from(literal.len())?
            )
        );
        assert!(failure.into_output().into_inner().is_empty());
    }
    Ok(())
}

#[test]
fn fixed_table_emits_ordered_deterministic_schema_valid_word_xml() -> Result<(), Box<dyn Error>> {
    let source = r#"document {
paragraph [Before]
table(
  columns: [40mm, 2.5cm, 1in],
  header: ["区域", "金额 & <总计>", "引号: \""],
  rows: [
    ['华东', "line\nnext", "\u{1F642}"],
    ["华南", "900", "5%"],
  ],
)
paragraph [After]
}
"#;
    let compiler = Compiler::new();
    let first = compiler.build(source, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let before = xml.find("<w:t>Before</w:t>").expect("leading paragraph");
    let table = xml.find("<w:tbl>").expect("table");
    let after = xml.find("<w:t>After</w:t>").expect("trailing paragraph");
    assert!(before < table && table < after);
    assert!(xml.contains(
        "<w:tblPr><w:tblW w:w=\"5125\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr>"
    ));
    assert!(xml.contains(
        "<w:tblGrid><w:gridCol w:w=\"2268\"/><w:gridCol w:w=\"1417\"/><w:gridCol w:w=\"1440\"/></w:tblGrid>"
    ));
    assert_eq!(xml.matches("<w:tr>").count(), 3);
    assert_eq!(xml.matches("<w:tblHeader/>").count(), 1);
    assert_eq!(xml.matches("<w:tc>").count(), 9);
    assert_eq!(xml.matches("<w:tcPr><w:tcW ").count(), 9);
    assert_eq!(xml.matches("</w:p></w:tc>").count(), 9);
    assert!(xml.contains("<w:t>金额 &amp; &lt;总计&gt;</w:t>"));
    assert!(xml.contains("<w:t>引号: &quot;</w:t>"));
    assert!(xml.contains("<w:t>line\nnext</w:t>"));
    assert!(xml.contains("<w:t>🙂</w:t>"));

    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    assert!(archive.by_name("word/_rels/document.xml.rels").is_err());
    drop(archive);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn typed_theme_and_paragraph_style_emit_deterministic_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = r#"theme {
  primary: #1F4E79
  fonts: (major: "Aptos Display", minor: "Source Han Sans SC")
}

style heading_1: paragraph {
  based_on: word.styles.normal
  font: (family: theme.fonts.major, size: 18pt, bold: true)
  color: theme.primary
  alignment: center
  spacing: (before: 12pt, after: 6pt)
  keep_with_next: true
}

document {
  paragraph(style: styles.heading_1) [Styled paragraph]
  paragraph [Plain paragraph]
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
            "word/theme/theme1.xml",
            "word/styles.xml",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert!(document_xml.contains("<w:pStyle w:val=\"DslParagraph1\"/>"));
    assert_eq!(
        document_xml
            .matches("<w:pStyle w:val=\"DslParagraph1\"/>")
            .count(),
        1
    );

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    assert!(styles_xml.contains(
        "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"DslParagraph1\">"
    ));
    assert!(styles_xml.contains("<w:name w:val=\"heading_1\"/>"));
    assert!(styles_xml.contains(
        "<w:rFonts w:asciiTheme=\"majorHAnsi\" w:hAnsiTheme=\"majorHAnsi\" \
         w:eastAsiaTheme=\"majorEastAsia\" w:cstheme=\"majorBidi\"/>"
    ));
    assert!(styles_xml.contains("<w:spacing w:before=\"240\" w:after=\"120\"/>"));
    assert!(styles_xml.contains("<w:jc w:val=\"center\"/>"));
    assert!(styles_xml.contains("<w:color w:val=\"auto\" w:themeColor=\"accent1\"/>"));
    assert!(styles_xml.contains("<w:sz w:val=\"36\"/><w:szCs w:val=\"36\"/>"));

    let theme_xml = zip_entry_text(&first_bytes, "word/theme/theme1.xml")?;
    assert!(theme_xml.contains("<a:accent1><a:srgbClr val=\"1F4E79\"/></a:accent1>"));
    assert!(theme_xml.contains("<a:majorFont><a:latin typeface=\"Aptos Display\"/>"));
    assert!(theme_xml.contains("<a:minorFont><a:latin typeface=\"Source Han Sans SC\"/>"));

    let relationships = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\""
    ));
    assert!(relationships.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\""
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
fn character_style_extensions_emit_deterministic_schema_valid_word_values()
-> Result<(), Box<dyn Error>> {
    const UNDERLINES: [(&str, &str); 18] = [
        ("none", "none"),
        ("single", "single"),
        ("words", "words"),
        ("double", "double"),
        ("thick", "thick"),
        ("dotted", "dotted"),
        ("dotted_heavy", "dottedHeavy"),
        ("dash", "dash"),
        ("dashed_heavy", "dashedHeavy"),
        ("dash_long", "dashLong"),
        ("dash_long_heavy", "dashLongHeavy"),
        ("dot_dash", "dotDash"),
        ("dash_dot_heavy", "dashDotHeavy"),
        ("dot_dot_dash", "dotDotDash"),
        ("dash_dot_dot_heavy", "dashDotDotHeavy"),
        ("wave", "wave"),
        ("wavy_heavy", "wavyHeavy"),
        ("wavy_double", "wavyDouble"),
    ];
    const BASELINES: [(&str, &str); 3] = [
        ("normal", "baseline"),
        ("superscript", "superscript"),
        ("subscript", "subscript"),
    ];
    const EMPHASIS_MARKS: [(&str, &str); 5] = [
        ("none", "none"),
        ("dot", "dot"),
        ("comma", "comma"),
        ("circle", "circle"),
        ("under_dot", "underDot"),
    ];

    let mut source = String::new();
    for (index, (dsl_value, _)) in UNDERLINES.into_iter().enumerate() {
        writeln!(
            source,
            "style underline_{index}: paragraph {{ font: (underline: {dsl_value}) }}"
        )?;
    }
    for (index, (dsl_value, _)) in BASELINES.into_iter().enumerate() {
        writeln!(
            source,
            "style baseline_{index}: paragraph {{ font: (baseline: {dsl_value}) }}"
        )?;
    }
    for (index, (dsl_value, _)) in EMPHASIS_MARKS.into_iter().enumerate() {
        writeln!(
            source,
            "style emphasis_{index}: paragraph {{ font: (emphasis_mark: {dsl_value}) }}"
        )?;
    }
    writeln!(
        source,
        "style strike_on: paragraph {{ font: (strikethrough: true) }}"
    )?;
    writeln!(
        source,
        "style strike_off: paragraph {{ font: (strikethrough: false) }}"
    )?;
    source.push_str(
        "document {\n\
           paragraph(style: styles.underline_17) [Underline]\n\
           paragraph(style: styles.baseline_1) [Superscript]\n\
           paragraph(style: styles.baseline_2) [Subscript]\n\
           paragraph(style: styles.strike_on) [Strikethrough]\n\
           paragraph(style: styles.emphasis_1) [Emphasis mark]\n\
         }\n",
    );

    let compiler = Compiler::new();
    let first_bytes = compiler
        .build(&source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    let repeated_bytes = compiler
        .build(&source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let styles_xml = zip_entry_text(&first_bytes, "word/styles.xml")?;
    for (_, word_value) in UNDERLINES {
        let element = format!("<w:u w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate underline value {word_value}"
        );
    }
    for (_, word_value) in BASELINES {
        let element = format!("<w:vertAlign w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate baseline value {word_value}"
        );
    }
    for (_, word_value) in EMPHASIS_MARKS {
        let element = format!("<w:em w:val=\"{word_value}\"/>");
        assert_eq!(
            styles_xml.matches(&element).count(),
            1,
            "missing or duplicate emphasis-mark value {word_value}"
        );
    }
    assert_eq!(styles_xml.matches("<w:strike/>").count(), 1);
    assert_eq!(styles_xml.matches("<w:strike w:val=\"0\"/>").count(), 1);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn inline_formatting_sugar_emits_deterministic_schema_valid_run_properties()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "document {\n",
        "  paragraph [plain __under__ ^super^ ~sub~ ~~strike~~ **bold __nested__**]\n",
        "  paragraph [literal _single_ ^^pair^^ ~open]\n",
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

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    assert_eq!(document_xml.matches("<w:u w:val=\"single\"/>").count(), 2);
    assert_eq!(
        document_xml
            .matches("<w:vertAlign w:val=\"superscript\"/>")
            .count(),
        1
    );
    assert_eq!(
        document_xml
            .matches("<w:vertAlign w:val=\"subscript\"/>")
            .count(),
        1
    );
    assert_eq!(document_xml.matches("<w:strike/>").count(), 1);
    assert!(document_xml.contains("<w:rPr><w:u w:val=\"single\"/></w:rPr><w:t>under</w:t>"));
    assert!(
        document_xml
            .contains("<w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>super</w:t>")
    );
    assert!(
        document_xml.contains("<w:rPr><w:vertAlign w:val=\"subscript\"/></w:rPr><w:t>sub</w:t>")
    );
    assert!(document_xml.contains("<w:rPr><w:strike/></w:rPr><w:t>strike</w:t>"));
    assert!(document_xml.contains("<w:rPr><w:b/><w:u w:val=\"single\"/></w:rPr><w:t>nested</w:t>"));
    assert!(document_xml.contains("<w:t>literal _single_ ^^pair^^ ~open</w:t>"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_theme_and_style_declarations_report_stable_diagnostics_without_writing()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            concat!(
                "theme { primary: #112233, fonts: (major: \"A\", minor: \"B\") }\n",
                "theme { primary: #445566, fonts: (major: \"C\", minor: \"D\") }\n",
                "paragraph [duplicate theme]\n",
            ),
            DiagnosticCode::DuplicateTheme,
        ),
        (
            "theme { primary: #12345, fonts: (major: \"A\", minor: \"B\") }\n\
             paragraph [invalid color]\n",
            DiagnosticCode::InvalidThemeProperty,
        ),
        (
            "style body: paragraph { keep_with_next: true }\n\
             style body: paragraph { keep_with_next: false }\n\
             paragraph [duplicate style]\n",
            DiagnosticCode::DuplicateStyle,
        ),
        (
            "style body: character { font: (size: 12pt) }\nparagraph [unsupported]\n",
            DiagnosticCode::UnsupportedStyleKind,
        ),
        (
            "style body: paragraph { font: (size: 0pt) }\nparagraph [invalid size]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (underline: blink) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (baseline: raised) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (strikethrough: yes) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { font: (emphasis_mark: triangle) }\nparagraph [invalid]\n",
            DiagnosticCode::InvalidStyleProperty,
        ),
        (
            "style body: paragraph { keep_with_next: true, keep_with_next: false }\n\
             paragraph [duplicate property]\n",
            DiagnosticCode::DuplicateStyleProperty,
        ),
        (
            "paragraph(style: styles.missing) [unknown style]\n",
            DiagnosticCode::UnknownStyle,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid theme or style source compiled successfully: {source:?}"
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
fn invalid_fixed_tables_report_precise_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "table(columns: [], rows: [])\n",
            DiagnosticCode::EmptyTableColumns,
        ),
        (
            "table(columns: [0pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [-1pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [50%], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [auto], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [4000000000pt], rows: [])\n",
            DiagnosticCode::InvalidTableWidth,
        ),
        (
            "table(columns: [1in, 1in], header: [\"only\"], rows: [])\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "table(columns: [1in, 1in], rows: [[\"only\"]])\n",
            DiagnosticCode::TableColumnMismatch,
        ),
        (
            "table(columns: [1in], rows: [[42]])\n",
            DiagnosticCode::InvalidTableArgument,
        ),
        (
            "table(columns: [1in], rows: [], style: \"Grid\")\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        (
            "table(columns: [1in], rows: [], span: 2)\n",
            DiagnosticCode::UnsupportedTableArgument,
        ),
        ("table(rows: [])\n", DiagnosticCode::MissingTableArgument),
        (
            "table(columns: [1in])\n",
            DiagnosticCode::MissingTableArgument,
        ),
        (
            "table(columns: [1in], rows: [[\"\\q\"]])\n",
            DiagnosticCode::InvalidStringEscape,
        ),
        (
            "table(columns: [1in], rows: [[\"\\u{1}\"]])\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid fixed table compiled successfully: {source:?}"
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

#[test]
fn inline_png_and_jpeg_emit_deduplicated_deterministic_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "# Heading\n",
        "- List item\n",
        "paragraph [Before]\n",
        "image(source: \"logo.png\", size: (width: 40mm, height: 20mm), alt: \"Logo & <mark>\")\n",
        "image(source: \"alias.png\", size: (width: 1in, height: 72pt), alt: \"Repeated logo\")\n",
        "image(source: \"misnamed.png\", size: (width: 2.54cm, height: 25.4mm), alt: \"Photo\")\n",
        "paragraph [After]\n",
    );
    let compiler = Compiler::new();
    let first = compiler.build_with_assets(source, &TestAssets, Cursor::new(Vec::new()))?;
    assert_eq!(
        first.manifest().entries(),
        &[
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
            "word/numbering.xml",
            "word/media/image1.png",
            "word/media/image2.jpg",
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build_with_assets(source, &TestAssets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert_eq!(document_xml.matches("<w:drawing>").count(), 3);
    assert_eq!(document_xml.matches("r:embed=\"rId3\"").count(), 2);
    assert_eq!(document_xml.matches("r:embed=\"rId4\"").count(), 1);
    assert_eq!(
        document_xml
            .matches("<wp:extent cx=\"1440000\" cy=\"720000\"/>")
            .count(),
        1
    );
    assert_eq!(
        document_xml
            .matches("<wp:extent cx=\"914400\" cy=\"914400\"/>")
            .count(),
        2
    );
    assert!(document_xml.contains("descr=\"Logo &amp; &lt;mark&gt;\""));
    assert!(document_xml.contains("<wp:docPr id=\"1\""));
    assert!(document_xml.contains("<wp:docPr id=\"2\""));
    assert!(document_xml.contains("<wp:docPr id=\"3\""));
    let before = document_xml
        .find("<w:t>Before</w:t>")
        .expect("before paragraph");
    let first_image = document_xml.find("<w:drawing>").expect("first image");
    let last_image = document_xml.rfind("<w:drawing>").expect("last image");
    let after = document_xml
        .find("<w:t>After</w:t>")
        .expect("after paragraph");
    assert!(before < first_image && first_image < last_image && last_image < after);

    assert_eq!(relationships_xml.matches("relationships/image").count(), 2);
    assert!(relationships_xml.contains(
        "Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\""
    ));
    assert!(relationships_xml.contains(
        "Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image2.jpg\""
    ));
    assert!(
        content_types_xml.contains("PartName=\"/word/media/image1.png\" ContentType=\"image/png\"")
    );
    assert!(
        content_types_xml
            .contains("PartName=\"/word/media/image2.jpg\" ContentType=\"image/jpeg\"")
    );

    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    let mut png = Vec::new();
    archive
        .by_name("word/media/image1.png")?
        .read_to_end(&mut png)?;
    let mut jpeg = Vec::new();
    archive
        .by_name("word/media/image2.jpg")?
        .read_to_end(&mut jpeg)?;
    assert_eq!(png, TEST_PNG);
    assert_eq!(jpeg, TEST_JPEG);
    drop(archive);

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}
#[test]
fn page_count_and_toc_fields_emit_deterministic_schema_valid_parts() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "paragraph [第 {{ word.page_number() }} 页，共 {{ word.page_count() }} 页]\n",
        "word.toc(\n",
        "  levels: 1..=3,\n",
        "  include_page_numbers: true,\n",
        "  hyperlinks: true,\n",
        ")\n",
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
        ]
    );
    let first_bytes = first.into_output().into_inner();
    let repeated_bytes = compiler
        .build(source, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();
    assert_eq!(first_bytes, repeated_bytes);

    let document_xml = zip_entry_text(&first_bytes, "word/document.xml")?;
    let settings_xml = zip_entry_text(&first_bytes, "word/settings.xml")?;
    let relationships_xml = zip_entry_text(&first_bytes, "word/_rels/document.xml.rels")?;
    let content_types_xml = zip_entry_text(&first_bytes, "[Content_Types].xml")?;
    assert_eq!(document_xml.matches("<w:fldSimple").count(), 2);
    assert!(
        document_xml.contains("<w:fldSimple w:instr=\" PAGE \" w:dirty=\"true\"></w:fldSimple>")
    );
    assert!(
        document_xml
            .contains("<w:fldSimple w:instr=\" NUMPAGES \" w:dirty=\"true\"></w:fldSimple>")
    );
    assert!(document_xml.contains(
        "<w:instrText xml:space=\"preserve\"> TOC \\o &quot;1-3&quot; \\h \\z \\u </w:instrText>"
    ));
    assert!(document_xml.contains("<w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/>"));
    assert!(document_xml.contains(
        "<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:fldChar w:fldCharType=\"end\"/>"
    ));
    assert!(!document_xml.contains(">1</w:t>"));
    assert!(!document_xml.contains(">3</w:t>"));
    assert_eq!(
        settings_xml,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:updateFields w:val=\"true\"/></w:settings>"
    );
    assert!(relationships_xml.contains(
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\""
    ));
    assert!(content_types_xml.contains(
        "PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\""
    ));

    let no_links = compiler
        .build(
            "word.toc(levels: 2..=4, include_page_numbers: false, hyperlinks: false)\n",
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let no_links_xml = zip_entry_text(&no_links, "word/document.xml")?;
    assert!(no_links_xml.contains(
        "<w:instrText xml:space=\"preserve\"> TOC \\o &quot;2-4&quot; \\n \\z \\u </w:instrText>"
    ));
    assert!(!no_links_xml.contains("\\h"));

    let mut document = WordprocessingDocument::new(Cursor::new(first_bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn invalid_fields_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "word.toc(include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::MissingFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, levels: 2..=4, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::DuplicateFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true, leader: dots)\n",
            DiagnosticCode::UnsupportedFieldArgument,
        ),
        (
            "word.toc(levels: 0..=3, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 3..=1, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 1..=10, include_page_numbers: true, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "word.toc(levels: 1..=3, include_page_numbers: yes, hyperlinks: true)\n",
            DiagnosticCode::InvalidFieldArgument,
        ),
        (
            "paragraph [{{ word.section_pages() }}]\n",
            DiagnosticCode::UnsupportedFieldCall,
        ),
        (
            "paragraph [{{ word.page_number(format: decimal) }}]\n",
            DiagnosticCode::UnsupportedFieldArgument,
        ),
    ];

    for (source, expected_code) in cases {
        let result = Compiler::new().build(source, Cursor::new(Vec::new()));
        let failure = match result {
            Err(BuildError::InvalidSource(failure)) => failure,
            Err(BuildError::Emit(error)) => return Err(Box::new(error)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "invalid field compiled successfully: {source:?}"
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

#[test]
fn invalid_images_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "image(size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "image(source: \"logo.png\", alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "image(source: \"logo.png\", size: (width: 1in, height: 1in))\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "image(source: \"logo.png\", size: (width: 1in), alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "image(source: \"logo.png\", source: \"photo.jpg\", size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::DuplicateImageArgument,
        ),
        (
            "image(source: \"logo.png\", size: (width: 0pt, height: 1in), alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "image(source: \"logo.png\", size: (width: -1pt, height: 1in), alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "image(source: \"logo.png\", size: (width: 4000000000pt, height: 1in), alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "image(source: \"logo.png\", size: (width: 50%, height: 1in), alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "image(source: \"bad.svg\", size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "image(source: \"bad.gif\", size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "image(source: \"animated.png\", size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "image(source: \"logo.png\", size: (width: 1in, height: 1in), alt: \"\\u{1}\")\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
        (
            "image(source: \"missing.png\", size: (width: 1in, height: 1in), alt: \"x\")\n",
            DiagnosticCode::AssetLoadFailed,
        ),
    ];

    for (source, expected_code) in cases {
        assert_invalid_image(source, expected_code)?;
    }

    for argument in [
        "placement",
        "crop",
        "rotation",
        "effects",
        "shadow",
        "caption",
        "url",
        "dpi",
        "intrinsic_size",
    ] {
        let source = format!(
            "image(source: \"logo.png\", size: (width: 1in, height: 1in), alt: \"x\", {argument}: \"unsupported\")\n"
        );
        assert_invalid_image(&source, DiagnosticCode::UnsupportedImageArgument)?;
    }

    let result = Compiler::new().build(
        "image(source: \"logo.png\", size: (width: 1in, height: 1in), alt: \"x\")\n",
        Cursor::new(Vec::new()),
    );
    let Err(BuildError::InvalidSource(failure)) = result else {
        return Err(io::Error::other("build without an asset store accepted an image").into());
    };
    assert_eq!(
        failure.diagnostics()[0].code(),
        DiagnosticCode::AssetLoadFailed
    );
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

fn assert_invalid_image(source: &str, expected_code: DiagnosticCode) -> Result<(), Box<dyn Error>> {
    let result = Compiler::new().build_with_assets(source, &TestAssets, Cursor::new(Vec::new()));
    let failure = match result {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => {
            return Err(io::Error::other(format!(
                "invalid image compiled successfully: {source:?}"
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
    Ok(())
}

fn animated_png() -> Vec<u8> {
    const ACTL_CHUNK: [u8; 20] = [
        0, 0, 0, 8, b'a', b'c', b'T', b'L', 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let mut bytes = TEST_PNG.to_vec();
    bytes.splice(33..33, ACTL_CHUNK);
    bytes
}

struct TestAssets;

impl AssetStore for TestAssets {
    type Error = &'static str;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        match key {
            "logo.png" | "alias.png" => Ok(TEST_PNG.to_vec()),
            "misnamed.png" | "photo.jpg" => Ok(TEST_JPEG.to_vec()),
            "bad.gif" => Ok(b"GIF89a".to_vec()),
            "bad.svg" => Ok(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec()),
            "animated.png" => Ok(animated_png()),
            _ => Err("test asset not found"),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
struct ObservedRun {
    text: String,
    bold: bool,
    italic: bool,
    preserves_space: bool,
}

struct CompiledDocx {
    bytes: Vec<u8>,
    main_document_xml: String,
}

impl CompiledDocx {
    fn compile(source: &str) -> Result<Self, Box<dyn Error>> {
        let bytes = Compiler::new()
            .build(source, Cursor::new(Vec::new()))?
            .into_output()
            .into_inner();
        let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
        let main_document_xml = {
            let mut part = archive.by_name("word/document.xml")?;
            let mut xml = String::new();
            part.read_to_string(&mut xml)?;
            xml
        };
        Ok(Self {
            bytes,
            main_document_xml,
        })
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn main_document_xml(&self) -> &str {
        &self.main_document_xml
    }

    fn paragraph_texts(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let mut reader = Reader::from_str(&self.main_document_xml);
        let mut in_text = false;
        let mut paragraphs = Vec::new();
        loop {
            match reader.read_event()? {
                Event::Start(start) if start.name().as_ref() == "w:t" => in_text = true,
                Event::Text(text) if in_text => paragraphs.push(text.as_ref().to_owned()),
                Event::End(end) if end.name().as_ref() == "w:t" => in_text = false,
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(paragraphs)
    }

    fn runs(&self) -> Result<Vec<ObservedRun>, Box<dyn Error>> {
        let mut reader = Reader::from_str(&self.main_document_xml);
        let mut current = None;
        let mut runs = Vec::new();
        loop {
            match reader.read_event()? {
                Event::Start(start) if start.name().as_ref() == "w:r" => {
                    current = Some(ObservedRun {
                        text: String::new(),
                        bold: false,
                        italic: false,
                        preserves_space: false,
                    });
                }
                Event::Empty(element) if element.name().as_ref() == "w:b" => {
                    if let Some(run) = &mut current {
                        run.bold = true;
                    }
                }
                Event::Empty(element) if element.name().as_ref() == "w:i" => {
                    if let Some(run) = &mut current {
                        run.italic = true;
                    }
                }
                Event::Start(start) if start.name().as_ref() == "w:t" => {
                    if let Some(run) = &mut current {
                        run.preserves_space =
                            start.attributes_raw().contains("xml:space=\"preserve\"");
                    }
                }
                Event::Text(text) => {
                    if let Some(run) = &mut current {
                        run.text.push_str(text.as_ref());
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:r" => {
                    if let Some(run) = current.take() {
                        runs.push(run);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(runs)
    }
}

fn zip_entry_text(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut entry = archive.by_name(name)?;
    let mut text = String::new();
    entry.read_to_string(&mut text)?;
    Ok(text)
}
