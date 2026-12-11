use std::error::Error;
use std::fs;
use std::io::{Cursor, Read};
use std::process::Command;

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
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
