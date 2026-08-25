use std::error::Error;
use std::fs;
use std::io::Cursor;
use std::process::Command;

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use tempfile::tempdir;
use zip::ZipArchive;

const TEST_PNG: &[u8] = include_bytes!("assets/pixel.png");

#[test]
fn compiles_a_file_with_default_output_and_asset_root() -> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let input = directory.path().join("report.wdoc");
    let output = directory.path().join("report.docx");
    fs::write(directory.path().join("pixel.png"), TEST_PNG)?;
    fs::write(
        &input,
        concat!(
            "metadata { title: \"CLI report\", language: \"en-US\" }\n",
            "image(source: \"pixel.png\", size: (width: 1in, height: 1in), alt: \"Pixel\")\n",
        ),
    )?;

    let result = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg(&input)
        .arg("--color")
        .arg("never")
        .output()?;
    assert!(
        result.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout)?,
        format!("wrote {}\n", output.display())
    );

    let bytes = fs::read(output)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes.clone()))?;
    assert!(archive.by_name("word/media/image1.png").is_ok());
    drop(archive);

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn diagnostics_leave_an_existing_output_untouched() -> Result<(), Box<dyn Error>> {
    let directory = tempdir()?;
    let input = directory.path().join("invalid.wdoc");
    let output = directory.path().join("protected.docx");
    let sentinel = b"existing output must survive";
    fs::write(
        &input,
        "metadata {\n  language: \"not_a_tag\"\n}\nparagraph [Must not emit]\n",
    )?;
    fs::write(&output, sentinel)?;

    let result = Command::new(env!("CARGO_BIN_EXE_word-dsl"))
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .arg("--color")
        .arg("never")
        .output()?;
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let stderr = String::from_utf8(result.stderr)?;
    assert!(stderr.contains("error[WD1142]"), "{stderr}");
    assert!(
        stderr.contains(input.to_string_lossy().as_ref()),
        "{stderr}"
    );
    assert!(stderr.contains("language: \"not_a_tag\""), "{stderr}");
    assert_eq!(fs::read(output)?, sentinel);
    Ok(())
}
