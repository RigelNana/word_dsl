use super::*;
#[test]
fn prose_desugaring_obeys_line_shape_escape_and_comment_rules() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "第一行正文\n",
        "第二行正文\n",
        "\n",
        "@p [显式段落。]\n",
        "\n",
        "paragraph\n",
        "for sale in 2026 is ordinary prose.\n",
        "\n",
        "\\@p [这一整行作为普通文字输出。]\n",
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
            "@p [这一整行作为普通文字输出。]",
            "上半句 下半句",
            "正文 // 中间双斜线保留",
        ]
    );
    assert!(!compiled.main_document_xml().contains("独立注释不输出"));
    assert!(!compiled.main_document_xml().contains("\\@p"));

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
    let compiled = CompiledDocx::compile("@p [**a **b** c**]")?;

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
fn cjk_and_strong_intraword_asterisks_parse_without_leaking_delimiters()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "字号采用**半磅**（half-points），**零损坏率、严格 Schema 合规**才是关键。\n\n",
        "中文*斜体*排版与作**者**均应正确生效。\n",
    );
    let compiled = CompiledDocx::compile(source)?;

    let runs = compiled.runs()?;
    let joined: String = runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(
        joined,
        "字号采用半磅（half-points），零损坏率、严格 Schema 合规才是关键。中文斜体排版与作者均应正确生效。"
    );
    assert!(runs.iter().any(|run| run.text == "半磅" && run.bold));
    assert!(
        runs.iter()
            .any(|run| run.text == "零损坏率、严格 Schema 合规" && run.bold)
    );
    assert!(runs.iter().any(|run| run.text == "斜体" && run.italic));
    assert!(runs.iter().any(|run| run.text == "者" && run.bold));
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
