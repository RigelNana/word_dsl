use std::error::Error;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use quick_xml::Reader;
use quick_xml::events::Event;
use word_dsl::{
    BuildError, Compiler, DiagnosticCode, Emitter, PackagePlan, Paragraph, SourceFile, Text,
    WordDocument,
};
use zip::ZipArchive;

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
}
