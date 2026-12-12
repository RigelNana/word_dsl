use std::error::Error;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{BuildError, Compiler, DiagnosticCode, InputValue, InputValues};
use zip::ZipArchive;

use super::CompiledDocx;

fn read_part(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut part = archive.by_name(name)?;
    let mut contents = String::new();
    part.read_to_string(&mut contents)?;
    Ok(contents)
}

fn validate_ooxml(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut document = WordprocessingDocument::new(Cursor::new(bytes.to_vec()))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

fn assert_invalid_source(
    source: &str,
    expected_code: DiagnosticCode,
) -> Result<(), Box<dyn Error>> {
    let result = Compiler::new().build(source, Cursor::new(Vec::new()));
    let Err(BuildError::InvalidSource(failure)) = result else {
        return Err(io::Error::other(format!("invalid source compiled: {source:?}")).into());
    };
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == expected_code),
        "expected {expected_code} for {source:?}, got: {:#?}",
        failure.diagnostics()
    );
    assert!(failure.into_output().into_inner().is_empty());
    Ok(())
}

#[test]
fn all_stem_omml_constructs_emit_deterministic_schema_valid_ooxml() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "settings {\n",
        "  math: {\n",
        "    font: \"Cambria Math\",\n",
        "    break_binary: .before,\n",
        "    break_binary_sub: .minus_minus,\n",
        "    small_frac: false,\n",
        "    display_defaults: true,\n",
        "    left_margin: 0pt,\n",
        "    right_margin: 0pt,\n",
        "    default_alignment: .center_group,\n",
        "    wrap_indent: 72pt,\n",
        "    integral_limits: .sub_sup,\n",
        "    nary_limits: .under_over,\n",
        "  }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section(page: { size: .a4, margin: { top: 28mm, right: 25mm, bottom: 28mm, left: 25mm } }) {\n",
        "    @p[设输入图像为 @math[I \\in \\mathbb{R}^{H \\times W \\times 3}]，掩码为 $M \\in \\{0, 1\\}^{H \\times W}$，价格区间 $50 到 $100 与转义 \\$x\\$ 保持原样。]\n",
        "    @math(number: \"(2-1)\", label: \"eq_iou\", spacing: { before: 6pt, after: 6pt }, size: .小四, color: #000000) {\n",
        "      \\mathrm{IoU} = \\frac{|P \\cap G|}{|P \\cup G|}\n",
        "    }\n",
        "    @math(number: \"(4-2)\", label: \"eq_dv\") {\n",
        "      D_v = \\frac{1}{|M|} \\sum_{i \\in M} \\left| V_{\\mathrm{rep}}(i) - V_{\\mathrm{ori}}(i) \\right|\n",
        "    }\n",
        "    @p[如式 @word.ref(\"eq_iou\") 与 @link(bookmark: \"eq_dv\")[式(4-2)] 所示。]\n",
        "    $$\n",
        "    \\int_0^{\\infty} e^{-x^2} \\, dx = \\frac{\\sqrt{\\pi}}{2} + \\sqrt[3]{a + b} + \\binom{n}{k} + \\sfrac{3}{4}\n",
        "    $$\n",
        "    @math(alignment: .center_group) {\n",
        "      \\lim_{x \\to 0} \\frac{\\sin\\left(x\\right)}{x} = 1, \\quad \\hat{y} + \\bar{x} + \\tilde{z} + \\vec{v} + \\dot{q} + \\ddot{q}\n",
        "    }\n",
        "    @math {\n",
        "      \\overline{A \\cup B} = \\underline{C} + \\underbrace{a + b}_{n \\text{ terms}} + \\overbrace{x + y}^{2} + \\overset{\\text{def}}{=} + \\underset{x}{\\arg\\min}\n",
        "    }\n",
        "    @math {\n",
        "      A = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}, \\quad f(x) = \\begin{cases} x^2 & x \\ge 0 \\\\ -x & x < 0 \\end{cases}\n",
        "    }\n",
        "    @math {\n",
        "      \\begin{aligned} a &= b + c \\\\ d &= e + f \\end{aligned}\n",
        "    }\n",
        "    @math {\n",
        "      \\boxed{\\mathbf{E} = \\mathcal{L}(\\mathfrak{g}, \\mathsf{S}, \\mathtt{T}) + \\boldsymbol{\\alpha}'}\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let second = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), second.bytes());

    let doc_xml = first.main_document_xml();
    assert!(
        doc_xml.contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    // Inline and display math
    assert!(doc_xml.contains("<m:oMath>"));
    assert!(doc_xml.contains("<m:oMathPara>"));
    // Fractions (bar, noBar, skw), radicals, scripts, n-ary, delimiters, func, limLow/limUpp, acc, bar, groupChr, matrix, eqArr, borderBox
    assert!(doc_xml.contains("<m:f>"));
    assert!(doc_xml.contains("<m:type m:val=\"noBar\"/>"));
    assert!(doc_xml.contains("<m:type m:val=\"skw\"/>"));
    assert!(doc_xml.contains("<m:rad>"));
    assert!(doc_xml.contains("<m:degHide m:val=\"1\"/>"));
    assert!(doc_xml.contains("<m:sSub>"));
    assert!(doc_xml.contains("<m:sSup>"));
    assert!(doc_xml.contains("<m:nary>"));
    assert!(doc_xml.contains("<m:limLoc m:val=\"undOvr\"/>"));
    assert!(doc_xml.contains("<m:limLoc m:val=\"subSup\"/>"));
    assert!(doc_xml.contains("<m:d>"));
    assert!(doc_xml.contains("<m:func>"));
    assert!(doc_xml.contains("<m:limLow>"));
    assert!(doc_xml.contains("<m:limUpp>"));
    assert!(doc_xml.contains("<m:acc>"));
    assert!(doc_xml.contains("<m:bar>"));
    assert!(doc_xml.contains("<m:groupChr>"));
    assert!(doc_xml.contains("<m:m>"));
    assert!(doc_xml.contains("<m:eqArr>"));
    assert!(doc_xml.contains("<m:aln/>"));
    assert!(doc_xml.contains("<m:borderBox>"));
    assert!(doc_xml.contains("<m:scr m:val=\"double-struck\"/>"));
    assert!(doc_xml.contains("<m:scr m:val=\"script\"/>"));
    assert!(doc_xml.contains("<m:scr m:val=\"fraktur\"/>"));
    assert!(doc_xml.contains("<m:scr m:val=\"sans-serif\"/>"));
    assert!(doc_xml.contains("<m:scr m:val=\"monospace\"/>"));
    assert!(doc_xml.contains("<m:nor/>"));
    // Auto-computed A4 content-width tab stops: (11906 - 1417 - 1417) = 9072, center = 4536
    assert!(doc_xml.contains("<w:tab w:val=\"center\" w:pos=\"4536\"/>"));
    assert!(doc_xml.contains("<w:tab w:val=\"end\" w:pos=\"9072\"/>"));
    // Display math defaults to single auto-expanding line spacing so Normal's exact line height never overlaps tall formulas
    assert!(doc_xml.contains("w:line=\"240\" w:lineRule=\"auto\""));
    // `\arg\min` combines into a single `arg min` limit operator
    assert!(doc_xml.contains("<m:t>arg min</m:t>"));
    // Equation label bookmarks, REF field, internal hyperlink, and currency preservation
    assert!(doc_xml.contains("w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\""));
    assert!(doc_xml.contains("w:bookmarkStart w:id=\"1\" w:name=\"DslBookmark2\""));
    assert!(doc_xml.contains("REF DslBookmark1"));
    assert!(doc_xml.contains("w:anchor=\"DslBookmark2\""));
    assert!(doc_xml.contains("价格区间 $50 到 $100 与转义 $x$ 保持原样。"));

    let settings_xml = read_part(first.bytes(), "word/settings.xml")?;
    assert!(
        settings_xml
            .contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    assert!(settings_xml.contains("<m:mathPr><m:mathFont m:val=\"Cambria Math\"/>"));
    assert!(settings_xml.contains("<m:naryLim m:val=\"undOvr\"/>"));

    validate_ooxml(first.bytes())?;
    Ok(())
}

#[test]
fn math_works_across_tables_headers_footers_notes_comments_textboxes_and_loops()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  eqs: list<string>\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section {\n",
        "    @header { @p[Header $\\alpha + \\beta$] }\n",
        "    @footer { @p[Footer @math[x^2]] }\n",
        "    @p[Body with footnote @footnote { @p[Note $a^2 + b^2 = c^2$] } and comment @comment(author: \"Reviewer\")[target]{ @p[Check $\\Delta E$] }.]\n",
        "    @table(columns: [4cm, 4cm]) {\n",
        "      @row { @cell[$\\Delta E$] @cell[@math(display: true)[\\sum_{i=1}^n x_i]] }\n",
        "    }\n",
        "    @textbox(width: 6cm, height: 3cm) {\n",
        "      @math { E = mc^2 }\n",
        "    }\n",
        "    @for eq in params.eqs {\n",
        "      @math(expr: eq)\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let mut inputs = InputValues::new();
    inputs.insert(
        "eqs",
        InputValue::List(vec![
            InputValue::String(r"a_1 = \frac{1}{2}".to_owned()),
            InputValue::String(r"a_2 = \sqrt{2}".to_owned()),
        ]),
    );
    let assets = word_dsl::FileSystemAssetStore::new(".")?;
    let bytes = Compiler::new()
        .build_with_inputs(source, &inputs, &assets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner();

    let header_xml = read_part(&bytes, "word/header1.xml")?;
    let footer_xml = read_part(&bytes, "word/footer1.xml")?;
    let footnotes_xml = read_part(&bytes, "word/footnotes.xml")?;
    let comments_xml = read_part(&bytes, "word/comments.xml")?;
    let settings_xml = read_part(&bytes, "word/settings.xml")?;

    assert!(
        header_xml
            .contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    assert!(
        footer_xml
            .contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    assert!(
        footnotes_xml
            .contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    assert!(
        comments_xml
            .contains("xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"")
    );
    // Auto-emits default Cambria Math <m:mathPr> even without explicit settings { math: ... }
    assert!(settings_xml.contains("<m:mathPr><m:mathFont m:val=\"Cambria Math\"/>"));

    validate_ooxml(&bytes)?;
    Ok(())
}

#[test]
fn non_math_document_omits_math_namespace_and_settings() -> Result<(), Box<dyn Error>> {
    let source = "@document { @p[Price is $50 to $100.] }\n";
    let compiled = CompiledDocx::compile(source)?;
    assert!(!compiled.main_document_xml().contains("xmlns:m="));
    assert!(!compiled.main_document_xml().contains("<m:oMath"));
    validate_ooxml(compiled.bytes())?;
    Ok(())
}

#[test]
fn invalid_math_inputs_report_stable_diagnostics_without_writing() -> Result<(), Box<dyn Error>> {
    assert_invalid_source(
        "@document { @p[@math[\\unknowncmd]] }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math { \\frac{a} } }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math { x_a_b } }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math { \\left( a + b } }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math { \\begin{pmatrix} a \\end{bmatrix} } }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math {} }\n",
        DiagnosticCode::InvalidMathExpression,
    )?;
    assert_invalid_source(
        "@document { @math(alignment: .invalid) { x } }\n",
        DiagnosticCode::InvalidMathArgument,
    )?;
    assert_invalid_source(
        "@document { @math(expr: \"x\") { x } }\n",
        DiagnosticCode::InvalidMathArgument,
    )?;
    assert_invalid_source(
        "@document { @math(unknown: true) { x } }\n",
        DiagnosticCode::UnsupportedMathArgument,
    )?;
    assert_invalid_source(
        "@document { @math(label: \"dup\") { x }\n@math(label: \"dup\") { y } }\n",
        DiagnosticCode::DuplicateBookmark,
    )?;
    assert_invalid_source(
        "---\nsettings { math: { integral_limits: .bad } }\n---\n@document { @p[x] }\n",
        DiagnosticCode::InvalidSettingsProperty,
    )?;
    Ok(())
}
