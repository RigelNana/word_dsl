use super::*;
#[test]
fn inline_png_and_jpeg_emit_deduplicated_deterministic_schema_valid_parts()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "# Heading\n",
        "- List item\n",
        "@p [Before]\n",
        "@image(source: \"logo.png\", size: { width: 40mm, height: 20mm }, alt: \"Logo & <mark>\")\n",
        "@image(source: \"alias.png\", size: { width: 1in, height: 72pt }, alt: \"Repeated logo\")\n",
        "@image(source: \"misnamed.png\", size: { width: 2.54cm, height: 25.4mm }, alt: \"Photo\")\n",
        "@p [After]\n",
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
fn invalid_images_report_specific_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "@image(size: { width: 1in, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "@image(source: \"logo.png\", alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 1in, height: 1in })\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 1in }, alt: \"x\")\n",
            DiagnosticCode::MissingImageArgument,
        ),
        (
            "@image(source: \"logo.png\", source: \"photo.jpg\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::DuplicateImageArgument,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 0pt, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "@image(source: \"logo.png\", size: { width: -1pt, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 4000000000pt, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 50%, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::InvalidImageSize,
        ),
        (
            "@image(source: \"bad.svg\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "@image(source: \"bad.gif\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "@image(source: \"animated.png\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
            DiagnosticCode::UnsupportedImageFormat,
        ),
        (
            "@image(source: \"logo.png\", size: { width: 1in, height: 1in }, alt: \"\\u{1}\")\n",
            DiagnosticCode::InvalidXmlCharacter,
        ),
        (
            "@image(source: \"missing.png\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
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
            "@image(source: \"logo.png\", size: {{ width: 1in, height: 1in }}, alt: \"x\", {argument}: \"unsupported\")\n"
        );
        assert_invalid_image(&source, DiagnosticCode::UnsupportedImageArgument)?;
    }

    let result = Compiler::new().build(
        "@image(source: \"logo.png\", size: { width: 1in, height: 1in }, alt: \"x\")\n",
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
