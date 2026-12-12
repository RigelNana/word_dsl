use std::error::Error;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use serde_json::Value;
use tempfile::tempdir;
use zip::ZipArchive;

#[test]
fn cli_reads_parameter_json_and_emits_schema_valid_specialized_docx() -> Result<(), Box<dyn Error>>
{
    let directory = tempdir()?;
    let source_path = directory.path().join("letter.wdsl");
    let params_path = directory.path().join("customer.json");
    let output_path = directory.path().join("letter.docx");
    fs::write(
        &source_path,
        concat!(
            "---\n",
            "params { customer: string, approved: bool }\n",
            "---\n",
            "@document {\n",
            "  @if params.approved { @p [Hello @params.customer] }\n",
            "  @else { @p [Rejected] }\n",
            "}\n",
        ),
    )?;
    fs::write(&params_path, r#"{"customer":"CLI & JSON","approved":true}"#)?;

    let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg(&source_path)
        .arg("--params")
        .arg(&params_path)
        .arg("--output")
        .arg(&output_path)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("wrote"));

    let bytes = fs::read(&output_path)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut xml)?;
    drop(archive);
    assert!(xml.contains("<w:t>Hello CLI &amp; JSON</w:t>"));
    assert!(!xml.contains("Rejected"));

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn cli_parameter_file_failure_does_not_create_output() -> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let source_path = directory.path().join("letter.wdsl");
    let params_path = directory.path().join("invalid.json");
    let output_path = directory.path().join("letter.docx");
    fs::write(
        &source_path,
        "---\nparams { customer: string }\n---\n@p [@params.customer]\n",
    )?;
    fs::write(&params_path, r#"{"customer":["unsupported"]}"#)?;

    let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg(&source_path)
        .arg("--params")
        .arg(&params_path)
        .arg("--output")
        .arg(&output_path)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("parameter `customer` requires string, found list")
    );
    assert!(!output_path.exists());
    Ok(())
}

#[test]
fn cli_emits_deterministic_schema_valid_page_and_column_layout() -> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let source_path = directory.path().join("layout.wdsl");
    let first_path = directory.path().join("first.docx");
    let second_path = directory.path().join("second.docx");
    fs::write(
        &source_path,
        concat!(
            "@section(\n",
            "  page: {\n",
            "    size: .a4,\n",
            "    orientation: .landscape,\n",
            "    margin: { top: 20mm, right: 21mm, bottom: 22mm, left: 23mm },\n",
            "    header_distance: 12mm,\n",
            "    footer_distance: 13mm,\n",
            "    gutter: 5mm,\n",
            "    mirror_margins: true,\n",
            "  },\n",
            "  columns: { count: 3, spacing: 12mm, separator: false },\n",
            ") { @p [CLI layout] }\n",
        ),
    )?;

    for output_path in [&first_path, &second_path] {
        let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
            .arg(&source_path)
            .arg("--output")
            .arg(output_path)
            .arg("--color")
            .arg("never")
            .output()?;
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let first_bytes = fs::read(&first_path)?;
    let second_bytes = fs::read(&second_path)?;
    assert_eq!(first_bytes, second_bytes);
    let mut archive = ZipArchive::new(Cursor::new(first_bytes.as_slice()))?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut xml)?;
    drop(archive);
    assert!(xml.contains(concat!(
        "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>",
        "<w:pgMar w:top=\"1134\" w:right=\"1191\" w:bottom=\"1247\" ",
        "w:left=\"1304\" w:header=\"680\" w:footer=\"737\" w:gutter=\"283\"/>",
        "<w:mirrorMargins/>",
        "<w:cols w:num=\"3\" w:space=\"680\" w:sep=\"0\"/>",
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
fn cli_build_and_check_emit_stable_json_reports() -> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let valid_path = directory.path().join("valid.wdsl");
    let invalid_path = directory.path().join("invalid.wdsl");
    let output_path = directory.path().join("valid.docx");

    fs::write(&valid_path, "# Title\n\nBody paragraph.\n")?;
    fs::write(&invalid_path, "@p(style: styles.missing)[Hi]\n")?;

    // 1. `word-dsl check --format json` succeeds without emitting DOCX
    let check_ok = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["check", "--format", "json"])
        .arg(&valid_path)
        .output()?;
    assert!(check_ok.status.success());
    let check_ok_json: Value = serde_json::from_slice(&check_ok.stdout)?;
    assert_eq!(check_ok_json["schema_version"].as_u64(), Some(1));
    assert_eq!(check_ok_json["ok"].as_bool(), Some(true));
    assert_eq!(
        check_ok_json["diagnostics"].as_array().map(Vec::len),
        Some(0)
    );
    assert!(!valid_path.with_extension("docx").exists());

    // 2. `word-dsl check --format json` fails with machine-readable JSON diagnostics
    let check_err = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["check", "--format", "json"])
        .arg(&invalid_path)
        .output()?;
    assert!(!check_err.status.success());
    let check_err_json: Value = serde_json::from_slice(&check_err.stdout)?;
    assert_eq!(check_err_json["ok"].as_bool(), Some(false));
    let diags = check_err_json["diagnostics"]
        .as_array()
        .expect("diagnostics array");
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0]["code"]
            .as_str()
            .is_some_and(|c| c.starts_with("WD"))
    );
    assert_eq!(diags[0]["span"]["start_line"].as_u64(), Some(1));

    // 3. `word-dsl build --format json` reports output path and writes valid DOCX
    let build_ok = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["build", "--format", "json"])
        .arg(&valid_path)
        .arg("--output")
        .arg(&output_path)
        .output()?;
    assert!(build_ok.status.success());
    let build_ok_json: Value = serde_json::from_slice(&build_ok.stdout)?;
    assert_eq!(build_ok_json["ok"].as_bool(), Some(true));
    assert_eq!(
        build_ok_json["output"].as_str(),
        Some(output_path.to_string_lossy().as_ref())
    );
    assert!(output_path.exists());
    Ok(())
}

#[test]
fn cli_fmt_subcommand_supports_stdin_stdout_check_and_inplace_idempotence()
-> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let source_path = directory.path().join("messy.wdsl");
    let messy =
        "---\nstyle  lead:paragraph{bold:true}\n---\n#   Hello\n\n@p(style:styles.lead)[World]\n";
    let expected = "---\nstyle lead: paragraph {\n  bold: true\n}\n---\n\n# Hello\n\n@p(style: styles.lead)[World]\n";
    fs::write(&source_path, messy)?;

    // 1. `--stdin` formats stdin -> stdout
    let mut child = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["fmt", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .expect("stdin pipe")
        .write_all(messy.as_bytes())?;
    let stdin_out = child.wait_with_output()?;
    assert!(stdin_out.status.success());
    assert_eq!(String::from_utf8(stdin_out.stdout)?, expected);

    // 2. `--check` fails before formatting and does not modify file
    let check_before = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["fmt", "--check"])
        .arg(&source_path)
        .output()?;
    assert!(!check_before.status.success());
    assert_eq!(fs::read_to_string(&source_path)?, messy);

    // 3. `--stdout` prints canonical output without modifying file
    let stdout_out = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["fmt", "--stdout"])
        .arg(&source_path)
        .output()?;
    assert!(stdout_out.status.success());
    assert_eq!(String::from_utf8(stdout_out.stdout)?, expected);
    assert_eq!(fs::read_to_string(&source_path)?, messy);

    // 4. In-place format writes atomically, then `--check` succeeds
    let inplace = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("fmt")
        .arg(&source_path)
        .output()?;
    assert!(inplace.status.success());
    assert_eq!(fs::read_to_string(&source_path)?, expected);

    let check_after = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["fmt", "--check"])
        .arg(&source_path)
        .output()?;
    assert!(check_after.status.success());
    Ok(())
}

#[test]
fn cli_lsp_subcommand_handles_stdio_handshake_and_clean_exit() -> Result<(), Box<dyn Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child.stdin.take().expect("piped stdin");
    let messages = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}"#,
        r#"{"jsonrpc":"2.0","method":"exit","params":null}"#,
    ];
    for body in messages {
        let frame = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
        stdin.write_all(frame.as_bytes())?;
    }
    stdin.flush()?;
    drop(stdin);

    let output = child.wait_with_output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("\"documentFormattingProvider\":true"));
    assert!(stdout.contains("\"hoverProvider\":true"));
    assert!(stdout.contains("\"definitionProvider\":true"));
    Ok(())
}

#[test]
fn cli_builds_and_checks_multi_file_project_and_reports_child_file_json_diagnostics()
-> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    fs::create_dir_all(dir.path().join("templates"))?;
    fs::create_dir_all(dir.path().join("chapters"))?;
    fs::write(
        dir.path().join("templates/base.wdsl"),
        concat!(
            "---\n",
            "preset a4: page { size: .a4, margin: 25mm }\n",
            "style body: paragraph { font: { family: \"SimSun\", size: 12pt } }\n",
            "component chapter() -> blocks {\n",
            "  @section(page: presets.a4) {\n",
            "    @children\n",
            "  }\n",
            "}\n",
            "---\n",
        ),
    )?;
    let ch1_path = dir.path().join("chapters/ch1.wdsl");
    fs::write(
        &ch1_path,
        "# 第一章\n@p(style: base.styles.body)[CLI 多文件构建成功]\n",
    )?;
    let main_path = dir.path().join("main.wdsl");
    fs::write(
        &main_path,
        concat!(
            "---\n",
            "import \"templates/base.wdsl\" as base\n",
            "---\n",
            "@document {\n",
            "  @base.chapter {\n",
            "    @include(\"chapters/ch1.wdsl\")\n",
            "  }\n",
            "}\n",
        ),
    )?;
    let out_path = dir.path().join("out.docx");

    let build_out = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("build")
        .arg(&main_path)
        .arg("--output")
        .arg(&out_path)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(
        build_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let bytes = fs::read(&out_path)?;
    let mut doc = WordprocessingDocument::new(Cursor::new(bytes.as_slice()))?;
    assert!(doc.validate()?.is_empty());

    // Introduce an error on line 2 of chapters/ch1.wdsl and verify JSON + human diagnostics.
    fs::write(
        &ch1_path,
        "# 第一章\n@p(style: base.styles.missing)[Broken]\n",
    )?;
    let check_json = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("check")
        .arg(&main_path)
        .arg("--format")
        .arg("json")
        .output()?;
    assert!(!check_json.status.success());
    let parsed: Value = serde_json::from_slice(&check_json.stdout)?;
    assert_eq!(parsed["ok"].as_bool(), Some(false));
    let first = &parsed["diagnostics"][0];
    assert_eq!(first["file"].as_str(), Some("chapters/ch1.wdsl"));
    assert_eq!(first["span"]["start_line"].as_u64(), Some(2));

    let check_human = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("check")
        .arg(&main_path)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(!check_human.status.success());
    let stderr = String::from_utf8_lossy(&check_human.stderr);
    assert!(stderr.contains("chapters/ch1.wdsl"), "stderr: {stderr}");
    Ok(())
}

#[test]
fn cli_builds_bibliography_and_captions_and_reports_unknown_citation_key()
-> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let refs_path = dir.path().join("refs.bib");
    fs::write(
        &refs_path,
        concat!(
            "@article{ma2024,\n",
            "  author = {Ma, Jun and He, Yuting and Li, Feifei and Han, Lin},\n",
            "  title = {Segment anything in medical images},\n",
            "  journal = {Nature Communications},\n",
            "  year = {2024},\n",
            "  volume = {15},\n",
            "  pages = {654}\n",
            "}\n",
        ),
    )?;
    let main_path = dir.path().join("paper.wdsl");
    fs::write(
        &main_path,
        concat!(
            "---\n",
            "bibliography \"refs.bib\"\n",
            "settings {\n",
            "  captions: {\n",
            "    figure: { prefix: \"图 \", chapter_level: 1, chapter_separator: \".\", separator: \"  \" }\n",
            "  }\n",
            "}\n",
            "---\n",
            "@word.tof()\n",
            "# 第一章 概述\n",
            "参见@cite(\"ma2024\")与@word.ref(\"fig_1\")。\n",
            "@caption(.figure, label: \"fig_1\")[系统总览]\n",
            "# 参考文献\n",
            "@bibliography(style: .gb_t_7714)\n",
        ),
    )?;
    let out_path = dir.path().join("paper.docx");

    let build_out = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("build")
        .arg(&main_path)
        .arg("--output")
        .arg(&out_path)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(
        build_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let bytes = fs::read(&out_path)?;
    let mut doc = WordprocessingDocument::new(Cursor::new(bytes.as_slice()))?;
    assert!(doc.validate()?.is_empty());

    // Now break the citation key and verify WD2104 JSON diagnostic without touching output.
    fs::write(
        &main_path,
        "---\nbibliography \"refs.bib\"\n---\n参见@cite(\"missing_key\").\n",
    )?;
    let check_json = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg("check")
        .arg(&main_path)
        .arg("--format")
        .arg("json")
        .output()?;
    assert!(!check_json.status.success());
    let parsed: Value = serde_json::from_slice(&check_json.stdout)?;
    assert_eq!(parsed["ok"].as_bool(), Some(false));
    assert_eq!(parsed["diagnostics"][0]["code"].as_str(), Some("WD2104"));
    Ok(())
}

#[test]
fn cli_progress_always_renders_zig_tree_osc_9_4_and_erases_on_completion()
-> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let png_bytes = include_bytes!("assets/pixel.png");
    fs::write(dir.path().join("fig.png"), png_bytes)?;
    fs::write(
        dir.path().join("tpl.wdsl"),
        "---\nstyle body: paragraph { font: { size: 12pt } }\n---\n",
    )?;
    let main_path = dir.path().join("main.wdsl");
    fs::write(
        &main_path,
        concat!(
            "---\n",
            "import \"tpl.wdsl\" as tpl\n",
            "---\n",
            "@p(style: tpl.styles.body)[Progress tree test]\n",
            "@image(source: \"fig.png\", size: { width: 2cm }, alt: \"pixel\")\n",
        ),
    )?;
    let out_path = dir.path().join("out.docx");

    // 1. `--progress always` renders full Zig tree + OSC 9;4 + clean erase to stderr
    let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["build", "--progress", "always", "--color", "never"])
        .arg(&main_path)
        .arg("--output")
        .arg(&out_path)
        .output()?;
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("wrote"));
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("\x1b[?2026h"), "missing sync start");
    assert!(stderr.contains("\x1b[?2026l"), "missing sync end");
    assert!(stderr.contains("\x1b[?25l"), "missing cursor hide");
    assert!(stderr.contains("\x1b]9;4;1;"), "missing OSC 9;4 progress");
    assert!(stderr.contains("├─ modules"), "missing modules row");
    assert!(stderr.contains("2 files"), "missing module count");
    assert!(stderr.contains("├─ frontend"), "missing frontend row");
    assert!(stderr.contains("eval + desugar"), "missing frontend detail");
    assert!(stderr.contains("├─ hir"), "missing hir row");
    assert!(stderr.contains("├─ mir"), "missing mir row");
    assert!(stderr.contains("layout + 1 image"), "missing image count");
    assert!(stderr.contains("├─ lir"), "missing lir row");
    assert!(stderr.contains("OPC parts"), "missing OPC parts count");
    assert!(stderr.contains("└─ emit"), "missing emit row");
    assert!(
        stderr.contains("[6/6] done in "),
        "missing persisted done summary"
    );
    assert!(stderr.contains("\x1b]9;4;0\x1b\\"), "missing OSC 9;4 clear");
    assert!(
        stderr.ends_with("\x1b[?25h\x1b[?2026l"),
        "expected persisted tree + cursor restore at end of stderr, got tail: {:?}",
        &stderr[stderr.len().saturating_sub(120)..]
    );

    // 2. Non-TTY `--progress auto` and `--progress never` stay completely silent on stderr
    for mode in ["auto", "never"] {
        let quiet = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
            .args(["build", "--progress", mode])
            .arg(&main_path)
            .arg("--output")
            .arg(&out_path)
            .output()?;
        assert!(quiet.status.success());
        assert!(
            quiet.stderr.is_empty(),
            "expected empty stderr for --progress {mode}, got: {:?}",
            String::from_utf8_lossy(&quiet.stderr)
        );
    }
    Ok(())
}

#[test]
fn cli_progress_with_pdf_stage_renders_7_node_tree_and_exports_pdf() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;

    #[cfg(unix)]
    let mock_bin = {
        use std::os::unix::fs::PermissionsExt;

        let mock_bin = dir.path().join("mock-wps2pdf");
        fs::write(
            &mock_bin,
            concat!(
                "#!/usr/bin/env bash\n",
                "set -euo pipefail\n",
                "sleep 0.12\n",
                "out=\"\"\n",
                "while [ $# -gt 0 ]; do\n",
                "  if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift 2; else shift; fi\n",
                "done\n",
                "printf '%%PDF-1.4\\n%%mock\\n' > \"$out\"\n",
            ),
        )?;
        let mut perms = fs::metadata(&mock_bin)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&mock_bin, perms)?;
        mock_bin
    };

    #[cfg(windows)]
    let mock_bin = {
        let mock_bin = dir.path().join("mock-wps2pdf.cmd");
        fs::write(
            &mock_bin,
            concat!(
                "@echo off\r\n",
                "setlocal\r\n",
                "set \"OUT=\"\r\n",
                ":loop\r\n",
                "if \"%~1\"==\"\" goto done\r\n",
                "if \"%~1\"==\"-o\" (\r\n",
                "  set \"OUT=%~2\"\r\n",
                "  shift\r\n",
                "  shift\r\n",
                "  goto loop\r\n",
                ")\r\n",
                "shift\r\n",
                "goto loop\r\n",
                ":done\r\n",
                "ping -n 2 127.0.0.1 >nul\r\n",
                "> \"%OUT%\" echo PDF-1.4\r\n",
            ),
        )?;
        mock_bin
    };

    let main_path = dir.path().join("thesis.wdsl");
    fs::write(&main_path, "# Chapter 1\n\nHello PDF progress.\n")?;
    let docx_path = dir.path().join("thesis.docx");
    let pdf_path = dir.path().join("thesis.pdf");

    let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .env("WORD_DSL_PDF_BIN", &mock_bin)
        .args(["build", "--pdf", "--progress", "always", "--color", "never"])
        .arg(&main_path)
        .arg("--output")
        .arg(&docx_path)
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(docx_path.is_file());
    assert!(pdf_path.is_file());

    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("thesis.docx"));
    assert!(stdout.contains("thesis.pdf"));

    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("[6/7] pdf (wps2pdf)"));
    assert!(stderr.contains("└─ pdf"));
    assert!(stderr.contains("updating fields & exporting..."));
    assert!(stderr.contains("\x1b]9;4;1;85\x1b\\"));
    assert!(stderr.contains("\x1b]9;4;1;100\x1b\\"));
    assert!(stderr.contains("[7/7] done in "));
    assert!(stderr.contains("\x1b]9;4;0\x1b\\"));
    assert!(
        stderr.ends_with("\x1b[?25h\x1b[?2026l"),
        "expected persisted 7-node summary + cursor restore at end of stderr, got tail: {:?}",
        &stderr[stderr.len().saturating_sub(120)..]
    );
    Ok(())
}

#[test]
fn cli_progress_on_diagnostic_failure_clears_tree_and_osc_before_rendering_errors()
-> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let bad_path = dir.path().join("broken.wdsl");
    fs::write(&bad_path, "@p(style: styles.nonexistent)[Oops]\n")?;

    let output = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .args(["check", "--progress", "always", "--color", "never"])
        .arg(&bad_path)
        .output()?;
    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr)?;
    assert!(
        stderr.contains("\x1b]9;4;2;"),
        "missing OSC 9;4 error state"
    );
    assert!(
        stderr.contains("failed in "),
        "missing persisted failed header"
    );
    assert!(stderr.contains("\x1b]9;4;0\x1b\\"), "missing OSC 9;4 clear");
    let restore_pos = stderr
        .rfind("\x1b[?25h\x1b[?2026l")
        .expect("progress tree must restore cursor before diagnostics");
    let diag_pos = stderr
        .find("WD1173")
        .expect("diagnostic WD1173 must appear after persisted failure tree");
    assert!(
        restore_pos < diag_pos,
        "diagnostics must be emitted strictly after progress finalization"
    );
    Ok(())
}
