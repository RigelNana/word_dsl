use super::*;
#[test]
fn compiler_matches_the_hand_built_lir_and_is_deterministic() -> Result<(), Box<dyn Error>> {
    let source = "@document {\n  @p [Hello, & Word <1>.]\n}\n";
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
        "---\n",
        "metadata {\n",
        "  title: \"季度 & 销售报告\"\n",
        "  author: [\"销售部\", \"财务部\"]\n",
        "  language: \"zh-CN\"\n",
        "}\n",
        "---\n",
        "@document { @p [Metadata contract] }\n",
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
                "---\n",
                "metadata {\n",
                "  title: 1\n",
                "  title: \"duplicate\"\n",
                "  author: []\n",
                "  language: \"not_a_tag\"\n",
                "  company: \"unsupported\"\n",
                "}\n",
                "---\n",
                "@p [Must not emit]\n",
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
                "---\n",
                "metadata { title: \"first\" }\n",
                "metadata { title: \"second\" }\n",
                "---\n",
                "@p [Must not emit]\n",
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
    let source = "@document {\n  @p [Hello\n}";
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
    let explicit = CompiledDocx::compile("@document {\n  @p [相同内容]\n}\n")?;
    let implicit = CompiledDocx::compile("@p [相同内容]\n")?;

    assert_eq!(explicit.bytes(), implicit.bytes());
    Ok(())
}
