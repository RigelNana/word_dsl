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
