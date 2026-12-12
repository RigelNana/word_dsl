use std::error::Error;
use std::io::{Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use word_dsl::{AssetStore, Compiler, DiagnosticCode, InMemoryModuleLoader, InputValues};
use zip::ZipArchive;

struct EmptyAssets;

impl AssetStore for EmptyAssets {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("no assets")
    }
}

fn read_zip_part(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut part = archive.by_name(name)?;
    let mut text = String::new();
    part.read_to_string(&mut text)?;
    Ok(text)
}

fn validate_ooxml(bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut doc = WordprocessingDocument::new(Cursor::new(bytes))?;
    let errors = doc.validate()?;
    assert!(
        errors.is_empty(),
        "OOXML schema validation failed:\n{errors:#?}"
    );
    Ok(())
}

fn build_with_loader(
    source: &str,
    loader: &InMemoryModuleLoader,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let inputs = InputValues::new();
    let bytes = Compiler::new()
        .build_with_modules(
            source,
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    Ok(bytes)
}

#[test]
fn gbt7714_bibtex_and_csl_json_citations_compression_links_and_hanging_indent()
-> Result<(), Box<dyn Error>> {
    let refs_bib = concat!(
        "@string{natcomm = \"Nature Communications\"}\n",
        "\n",
        "@article{ma2024,\n",
        "  author = {Ma, Jun and He, Yuting and Li, Feifei and Han, Lin},\n",
        "  title = {Segment anything in medical images},\n",
        "  journal = natcomm,\n",
        "  year = {2024},\n",
        "  volume = {15},\n",
        "  pages = {654}\n",
        "}\n",
        "\n",
        "@article{yu2024,\n",
        "  author = {于红刚 and 王洛伟 and 张三 and 李四},\n",
        "  title = {上消化道内镜人工智能系统临床应用专家共识(2023，武汉)},\n",
        "  journal = {中华消化内镜杂志},\n",
        "  year = {2024},\n",
        "  volume = {41},\n",
        "  number = {2},\n",
        "  pages = {85--96}\n",
        "}\n",
        "\n",
        "@inproceedings{pogorelov2017,\n",
        "  author = {Pogorelov, Konstantin and Randel, Kristin Ranheim and Griwodz, Carsten and Eskeland, Sigrun Losada},\n",
        "  title = {Kvasir: A multi-class image dataset for computer aided gastrointestinal disease detection},\n",
        "  booktitle = {Proceedings of the 8th ACM on Multimedia Systems Conference},\n",
        "  year = {2017},\n",
        "  pages = {164--169}\n",
        "}\n",
        "\n",
        "@article{borgli2020,\n",
        "  author = {Borgli, Hanna and Thambawita, Vajira and Smedsrud, Pia H. and Hicks, Steven},\n",
        "  title = {HyperKvasir, a comprehensive multi-class image and video dataset for gastrointestinal endoscopy},\n",
        "  journal = {Scientific Data},\n",
        "  year = {2020},\n",
        "  volume = {7},\n",
        "  pages = {283}\n",
        "}\n",
        "\n",
        "@online{online_ref,\n",
        "  author = {{World Health Organization}},\n",
        "  title = {Global Endoscopy Guidelines},\n",
        "  year = {2023},\n",
        "  url = {https://example.org/guidelines}\n",
        "}\n",
    );

    let extra_json = r#"[
      {
        "id": "csl_book",
        "type": "book",
        "author": [{"family": "Knuth", "given": "Donald Ervin"}],
        "title": "The TeXbook",
        "publisher": "Addison-Wesley",
        "publisher-place": "Reading",
        "issued": {"date-parts": [[1984]]}
      }
    ]"#;

    let main = concat!(
        "---\n",
        "bibliography {\n",
        "  sources: [\"refs.bib\", \"extra.json\"]\n",
        "  style: .gb_t_7714\n",
        "  sort: .citation_order\n",
        "  superscript: true\n",
        "  compress: true\n",
        "  links: true\n",
        "}\n",
        "---\n",
        "# 绪论\n",
        "\n",
        "医学影像分割方法进展迅速@cite(\"ma2024\", \"yu2024\", \"pogorelov2017\")。\n",
        "\n",
        "跨文献组合引用@cite(\"ma2024\", \"yu2024\", \"borgli2020\", \"csl_book\", \"online_ref\")与行内引用@cite(\"ma2024\", mode: .inline)。\n",
        "\n",
        "# 参考文献\n",
        "\n",
        "@bibliography(style: .gb_t_7714)\n",
    );

    let loader = InMemoryModuleLoader::new()
        .with_file("refs.bib", refs_bib)
        .with_file("extra.json", extra_json);

    let bytes_first = build_with_loader(main, &loader)?;
    let bytes_second = build_with_loader(main, &loader)?;
    assert_eq!(
        bytes_first, bytes_second,
        "docx output must be deterministic"
    );
    validate_ooxml(&bytes_first)?;

    let doc_xml = read_zip_part(&bytes_first, "word/document.xml")?;

    // Superscript compressed range [1-3] with clickable internal hyperlink anchors.
    assert!(
        doc_xml.contains("<w:vertAlign w:val=\"superscript\"/>"),
        "GB/T 7714 citations must render as superscript by default:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("<w:hyperlink w:anchor=\"DslBookmark"),
        "citations must emit clickable internal hyperlinks to bibliography entries"
    );
    assert!(
        doc_xml.contains("<w:t>[</w:t>") && doc_xml.contains("<w:t>-</w:t>"),
        "compressed range [1-3] must emit bracket and dash separators"
    );
    // 2 consecutive items stay comma-separated (`1, 2`), while 3 consecutive items compress (`4-6`).
    assert!(
        doc_xml.contains("<w:t xml:space=\"preserve\">, </w:t>"),
        "non-compressed consecutive pairs must emit `, ` separator"
    );

    // GB/T 7714-2015 bilingual formatting checks:
    // - English 4-author truncation -> `et al.`
    // - Chinese 4-author truncation -> `等`
    // - `@string` macro expansion -> `Nature Communications`
    // - Document type codes `[J]`, `[C]//`, `[M]`, `[EB/OL]`
    assert!(doc_xml.contains("Ma J, He Y, Li F, et al. Segment anything in medical images[J]. Nature Communications, 2024, 15: 654."));
    assert!(doc_xml.contains("于红刚, 王洛伟, 张三, 等. 上消化道内镜人工智能系统临床应用专家共识(2023，武汉)[J]. 中华消化内镜杂志, 2024, 41(2): 85-96."));
    assert!(doc_xml.contains("[C]//Proceedings of the 8th ACM on Multimedia Systems Conference."));
    assert!(doc_xml.contains("Knuth D E. The TeXbook[M]. Reading: Addison-Wesley, 1984."));
    assert!(doc_xml.contains("World Health Organization. Global Endoscopy Guidelines[EB/OL]. 2023. https://example.org/guidelines."));

    // Default hanging indent (24pt = 480 twips) + tab stop + entry bookmark.
    assert!(
        doc_xml.contains("<w:ind w:start=\"480\" w:hanging=\"480\"/>"),
        "GB/T 7714 bibliography entries must use hanging indentation:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("<w:tab w:val=\"start\" w:pos=\"480\"/>"),
        "GB/T 7714 bibliography entries must emit matching hanging tab stop"
    );
    assert!(doc_xml.contains("<w:bookmarkStart "));
    assert!(doc_xml.contains("[1]"));
    assert!(doc_xml.contains("[6]"));

    Ok(())
}

#[test]
fn ieee_apa_mla_chicago_styles_italics_narrative_and_disambiguation() -> Result<(), Box<dyn Error>>
{
    let refs_bib = concat!(
        "@article{smith2024b,\n",
        "  author = {Smith, Alice},\n",
        "  title = {Second study on imaging},\n",
        "  journal = {Journal of Vision},\n",
        "  year = {2024},\n",
        "  volume = {12},\n",
        "  pages = {20--30}\n",
        "}\n",
        "@article{smith2024a,\n",
        "  author = {Smith, Alice},\n",
        "  title = {First study on imaging},\n",
        "  journal = {Journal of Vision},\n",
        "  year = {2024},\n",
        "  volume = {11},\n",
        "  pages = {1--10}\n",
        "}\n",
        "@book{knuth1984,\n",
        "  author = {Knuth, Donald E.},\n",
        "  title = {The TeXbook},\n",
        "  publisher = {Addison-Wesley},\n",
        "  year = {1984}\n",
        "}\n",
    );
    let loader = InMemoryModuleLoader::new().with_file("refs.bib", refs_bib);

    // 1. APA author-year style with narrative mode, locator, author-year sorting & 2024a/2024b disambiguation
    let apa_doc = concat!(
        "---\n",
        "bibliography {\n",
        "  source: \"refs.bib\"\n",
        "  style: .apa\n",
        "  sort: .author_year\n",
        "  links: true\n",
        "}\n",
        "---\n",
        "See @cite(\"knuth1984\", locator: \"p. 42\") and @cite(\"smith2024a\", \"smith2024b\").\n",
        "As shown by @cite(\"knuth1984\", mode: .narrative).\n",
        "\n",
        "@bibliography()\n",
    );
    let apa_bytes = build_with_loader(apa_doc, &loader)?;
    validate_ooxml(&apa_bytes)?;
    let apa_xml = read_zip_part(&apa_bytes, "word/document.xml")?;
    assert!(
        apa_xml.contains(">Knuth, 1984</w:t></w:r></w:hyperlink><w:r><w:t>, p. 42)"),
        "APA locator failed:\n{apa_xml}"
    );
    assert!(
        apa_xml.contains("Knuth (</w:t></w:r><w:hyperlink w:anchor=\"DslBookmark1\"><w:r><w:t>1984</w:t></w:r></w:hyperlink><w:r><w:t>)"),
        "APA narrative mode failed:\n{apa_xml}"
    );
    assert!(
        apa_xml.contains("2024a"),
        "APA disambiguation 2024a missing:\n{apa_xml}"
    );
    assert!(
        apa_xml.contains("2024b"),
        "APA disambiguation 2024b missing:\n{apa_xml}"
    );
    assert!(
        apa_xml.contains("<w:i/>"),
        "APA journal/book titles must be italicized"
    );
    // In author_year order, Knuth (1984) appears before Smith (2024a)
    let knuth_pos = apa_xml.find("The TeXbook").expect("Knuth entry present");
    let smith_pos = apa_xml
        .find("First study on imaging")
        .expect("Smith entry present");
    assert!(
        knuth_pos < smith_pos,
        "author_year sort must order Knuth before Smith"
    );

    // 2. IEEE, MLA, and Chicago all emit schema-valid OOXML with italicized containers
    for style in [".ieee", ".mla", ".chicago"] {
        let doc = format!(
            concat!(
                "---\n",
                "bibliography \"refs.bib\"\n",
                "---\n",
                "Body text @cite(\"knuth1984\", \"smith2024a\").\n",
                "\n",
                "@bibliography(style: {style})\n",
            ),
            style = style
        );
        let bytes = build_with_loader(&doc, &loader)?;
        validate_ooxml(&bytes)?;
        let xml = read_zip_part(&bytes, "word/document.xml")?;
        assert!(
            xml.contains("<w:i/>"),
            "style {style} must italicize book/journal titles"
        );
        if style == ".ieee" {
            // IEEE numeric citations are non-superscript by default
            assert!(
                !xml.contains("<w:vertAlign w:val=\"superscript\"/>"),
                "IEEE citations should default to inline numeric mode"
            );
        }
    }

    Ok(())
}

#[test]
fn captions_auto_math_raw_seq_cross_refs_and_tof_tot_list_of() -> Result<(), Box<dyn Error>> {
    // Test 1: Chapter-prefixed captions WITHOUT heading outline numbering
    // (must NOT emit `STYLEREF 1 \s` which causes Word field errors on unnumbered headings,
    //  but MUST emit native `SEQ ... \s 1` with deterministic chapter prefix & cached numbers).
    let unnumbered_headings_doc = concat!(
        "---\n",
        "style cap_style: paragraph {\n",
        "  font: { family: \"SimSun\", size: 10.5pt }\n",
        "  alignment: .center\n",
        "}\n",
        "settings {\n",
        "  captions: {\n",
        "    figure: { prefix: \"图 \", chapter_level: 1, chapter_separator: \".\", separator: \"  \", style: styles.cap_style }\n",
        "    table: { prefix: \"表 \", chapter_level: 1, chapter_separator: \".\", separator: \"  \", style: styles.cap_style }\n",
        "    equation: { prefix: \"(\", suffix: \")\", chapter_level: 1, chapter_separator: \"-\" }\n",
        "  }\n",
        "}\n",
        "---\n",
        "@word.tof()\n",
        "@word.tot()\n",
        "@word.list_of(\"Listing\")\n",
        "\n",
        "# 第一章 绪论\n",
        "\n",
        "如@word.ref(\"fig_arch\")和公式@word.ref(\"eq_loss\")所示，参见@word.ref(\"plain_bm\")。\n",
        "@bookmark(\"plain_bm\")[普通书签]\n",
        "\n",
        "@caption(.figure, label: \"fig_arch\")[系统总体架构图]\n",
        "@caption(.figure, label: \"fig_flow\")[训练流程图]\n",
        "@caption(.table, label: \"tbl_metrics\")[评价指标汇总]\n",
        "@caption(\"Listing\", label: \"lst_1\")[核心伪代码]\n",
        "\n",
        "@math(number: .auto, label: \"eq_loss\") {\n",
        "  L = \\alpha L_1 + \\beta L_2\n",
        "}\n",
        "\n",
        "步骤@word.seq(\"Step\", format: .upper_roman)、步骤@word.seq(\"Step\", format: .upper_roman)、跳跃至@word.seq(\"Step\", format: .upper_roman, restart: 5)。\n",
        "\n",
        "# 第二章 实验结果\n",
        "\n",
        "@caption(.figure, label: \"fig_res\")[实验对比结果]\n",
        "@math(number: .auto, label: \"eq_acc\") {\n",
        "  \\text{Acc} = \\frac{TP + TN}{N}\n",
        "}\n",
        "第二章见@word.ref(\"fig_res\")与公式@word.ref(\"eq_acc\")。\n",
    );

    let loader = InMemoryModuleLoader::new();
    let bytes1 = build_with_loader(unnumbered_headings_doc, &loader)?;
    let bytes2 = build_with_loader(unnumbered_headings_doc, &loader)?;
    assert_eq!(
        bytes1, bytes2,
        "captions/SEQ output must be byte-deterministic"
    );
    validate_ooxml(&bytes1)?;

    let doc_xml = read_zip_part(&bytes1, "word/document.xml")?;
    let settings_xml = read_zip_part(&bytes1, "word/settings.xml")?;

    // Update fields on open must be set whenever SEQ / TOF / TOT / REF fields exist.
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));

    // TOF, TOT, and custom ListOf emit native TOC \c fields (quotes XML-escaped inside w:instr).
    assert!(
        doc_xml.contains("TOC \\c &quot;Figure&quot; \\h \\z")
            || doc_xml.contains("TOC \\c \"Figure\" \\h \\z"),
        "missing TOF field:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("TOC \\c &quot;Table&quot; \\h \\z")
            || doc_xml.contains("TOC \\c \"Table\" \\h \\z"),
        "missing TOT field:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("TOC \\c &quot;Listing&quot; \\h \\z")
            || doc_xml.contains("TOC \\c \"Listing\" \\h \\z"),
        "missing ListOf Listing field:\n{doc_xml}"
    );

    // Without heading numbering: NO STYLEREF \s, YES SEQ \s 1.
    assert!(!doc_xml.contains("STYLEREF 1 \\s"));
    assert!(doc_xml.contains("SEQ Figure \\* ARABIC \\s 1"));
    assert!(doc_xml.contains("SEQ Table \\* ARABIC \\s 1"));
    assert!(doc_xml.contains("SEQ Equation \\* ARABIC \\s 1"));
    assert!(doc_xml.contains("SEQ Listing \\* ARABIC"));

    // Raw @word.seq with format + restart.
    assert!(doc_xml.contains("SEQ Step \\* ROMAN"));
    assert!(doc_xml.contains("SEQ Step \\* ROMAN \\r 5"));
    assert!(doc_xml.contains("<w:t>II</w:t>"));
    assert!(doc_xml.contains("<w:t>V</w:t>"));

    // Cached labels backfilled onto `@word.ref` for captions & auto-math (including chapter reset!).
    assert!(doc_xml.contains("<w:t>图 1.1</w:t>"));
    assert!(doc_xml.contains("<w:t>图 2.1</w:t>"));
    assert!(doc_xml.contains("<w:t>(1-1)</w:t>"));
    assert!(doc_xml.contains("<w:t>(2-1)</w:t>"));

    // Legacy plain `@bookmark` + `@word.ref` continues to use `<w:fldSimple>`.
    assert!(doc_xml.contains("<w:fldSimple w:instr=\" REF "));

    // Auto-numbered `@math` preserves OMML + center/end tab stops.
    assert!(doc_xml.contains("<m:oMath>"));
    assert!(doc_xml.contains("<w:tab w:val=\"center\""));
    assert!(doc_xml.contains("<w:tab w:val=\"end\""));

    // Test 2: WITH `apply_to_headings: true` outline numbering -> emits native `STYLEREF 1 \s`!
    let numbered_headings_doc = concat!(
        "---\n",
        "numbering thesis_headings {\n",
        "  apply_to_headings: true\n",
        "  levels: [\n",
        "    { format: .decimal, text: \"第%1章\", indent: 0pt, hanging: 0pt }\n",
        "  ]\n",
        "}\n",
        "settings {\n",
        "  captions: {\n",
        "    figure: { prefix: \"图 \", chapter_level: 1, chapter_separator: \".\", separator: \" \" }\n",
        "    equation: { prefix: \"(\", suffix: \")\", chapter_level: 1, chapter_separator: \"-\" }\n",
        "  }\n",
        "}\n",
        "---\n",
        "# 第一章\n",
        "@caption(.figure, label: \"f1\")[架构]\n",
        "@math(number: .auto, label: \"e1\") { E = m c^2 }\n",
    );
    let numbered_bytes = build_with_loader(numbered_headings_doc, &loader)?;
    validate_ooxml(&numbered_bytes)?;
    let numbered_xml = read_zip_part(&numbered_bytes, "word/document.xml")?;
    assert!(
        numbered_xml.contains("STYLEREF 1 \\s"),
        "numbered headings must emit native STYLEREF 1 \\s field:\n{numbered_xml}"
    );
    assert!(numbered_xml.contains("SEQ Figure \\* ARABIC \\s 1"));
    assert!(numbered_xml.contains("SEQ Equation \\* ARABIC \\s 1"));

    Ok(())
}

#[test]
fn modular_template_and_included_chapters_share_bibliography_and_captions()
-> Result<(), Box<dyn Error>> {
    let tpl = concat!(
        "---\n",
        "style cap: paragraph { font: { family: \"SimSun\", size: 10.5pt }, alignment: .center }\n",
        "settings {\n",
        "  captions: {\n",
        "    figure: { prefix: \"图 \", chapter_level: 1, chapter_separator: \".\", separator: \"  \", style: styles.cap }\n",
        "  }\n",
        "}\n",
        "bibliography { style: .gb_t_7714, superscript: true, compress: true, links: true }\n",
        "---\n",
    );
    let ch1 = concat!(
        "# 第一章 引言\n",
        "\n",
        "文献研究见@cite(\"knuth1984\", \"lamport1994\")，整体流程见@word.ref(\"fig_ch2\")。\n",
        "@caption(.figure, label: \"fig_ch1\")[第一章示意]\n",
    );
    let ch2 = concat!(
        "# 第二章 方法\n",
        "\n",
        "延续@word.ref(\"fig_ch1\")的设计，进一步参考@cite(\"doe2025\")。\n",
        "@caption(.figure, label: \"fig_ch2\")[第二章结构]\n",
    );
    let refs_ch = "# 参考文献\n\n@bibliography()\n";
    let refs_bib = concat!(
        "@book{knuth1984, author = {Knuth, Donald E.}, title = {The TeXbook}, publisher = {Addison-Wesley}, year = {1984}}\n",
        "@book{lamport1994, author = {Lamport, Leslie}, title = {LaTeX}, publisher = {Addison-Wesley}, year = {1994}}\n",
        "@article{doe2025, author = {Doe, Jane}, title = {Modular Typesetting}, journal = {DocSys}, year = {2025}, volume = {1}, pages = {1--12}}\n",
    );
    let main = concat!(
        "---\n",
        "import \"templates/paper.wdsl\" as paper\n",
        "bibliography \"refs.bib\"\n",
        "---\n",
        "@document {\n",
        "  @word.tof()\n",
        "  @include(\"chapters/ch1.wdsl\")\n",
        "  @include(\"chapters/ch2.wdsl\")\n",
        "  @include(\"chapters/refs.wdsl\")\n",
        "}\n",
    );

    let loader = InMemoryModuleLoader::new()
        .with_file("templates/paper.wdsl", tpl)
        .with_file("chapters/ch1.wdsl", ch1)
        .with_file("chapters/ch2.wdsl", ch2)
        .with_file("chapters/refs.wdsl", refs_ch)
        .with_file("refs.bib", refs_bib);

    let bytes = build_with_loader(main, &loader)?;
    validate_ooxml(&bytes)?;
    let doc_xml = read_zip_part(&bytes, "word/document.xml")?;
    assert!(doc_xml.contains("<w:t>图 1.1</w:t>"));
    assert!(doc_xml.contains("<w:t>图 2.1</w:t>"));
    assert!(doc_xml.contains("Knuth D E. The TeXbook[M]."));
    assert!(doc_xml.contains("Doe J. Modular Typesetting[J]."));
    Ok(())
}

#[test]
fn bibliography_and_caption_diagnostics_and_no_write() {
    let inputs = InputValues::new();

    // 1. Missing bibliography file -> WD2101 + zero bytes written
    let mut output = Cursor::new(Vec::new());
    let err = Compiler::new()
        .build_with_modules(
            "---\nbibliography \"missing.bib\"\n---\n@p[Hi]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &InMemoryModuleLoader::new(),
            &mut output,
        )
        .expect_err("missing bibliography file must fail");
    let diags = err.diagnostics().expect("expected diagnostics error");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::BibliographyLoadFailed)
    );
    assert!(
        output.into_inner().is_empty(),
        "must write 0 bytes on error"
    );

    // 2. Malformed BibTeX syntax -> WD2102
    let loader_bad_bib =
        InMemoryModuleLoader::new().with_file("bad.bib", "@article{broken, title = {unterminated");
    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"bad.bib\"\n---\n@p[Hi]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_bad_bib,
        )
        .expect_err("malformed bibtex must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::InvalidBibliographySyntax)
    );

    // 3. Duplicate bibliography key -> WD2103
    let loader_dup = InMemoryModuleLoader::new().with_file(
        "dup.bib",
        "@article{k1, title={A}, year={2024}}\n@article{k1, title={B}, year={2025}}\n",
    );
    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"dup.bib\"\n---\n@p[Hi]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_dup,
        )
        .expect_err("duplicate bib key must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::DuplicateBibliographyKey)
    );

    // 4. Unknown citation key -> WD2104
    let loader_ok = InMemoryModuleLoader::new()
        .with_file("refs.bib", "@article{known, title={Ok}, year={2024}}\n");
    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"refs.bib\"\n---\nSee @cite(\"unknown_key\").\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_ok,
        )
        .expect_err("unknown citation key must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::UnknownCitationKey)
    );

    // 5. Missing @cite key -> WD2108, unknown @cite arg -> WD2111
    let diags = Compiler::new()
        .check("See @cite().\n")
        .expect_err("empty @cite must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::MissingCiteArgument)
    );

    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"refs.bib\"\n---\nSee @cite(\"known\", bogus: true).\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_ok,
        )
        .expect_err("unknown @cite arg must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::UnsupportedCiteArgument)
    );

    // 6. Missing @caption kind -> WD4032
    let diags = Compiler::new()
        .check("@caption()[No kind]\n")
        .expect_err("missing caption kind must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::MissingCaptionArgument)
    );

    // 7. Nested @cite inside @link or @ins rejected
    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"refs.bib\"\n---\n@link(url: \"https://example.com\")[Click @cite(\"known\")]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_ok,
        )
        .expect_err("nested @cite inside @link must fail");
    assert!(diags.iter().any(|d| d.code() == DiagnosticCode::NestedLink));

    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography \"refs.bib\"\n---\n@ins(author: \"A\", date: \"2026-01-01T00:00:00Z\")[@cite(\"known\")]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader_ok,
        )
        .expect_err("@cite inside @ins must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::UnsupportedRevisionContent)
    );
}

#[test]
fn word_ref_paragraph_number_modes_and_validation() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "numbering refs_num {\n",
        "  levels: [{ format: .decimal, text: \"[%1]\", indent: 24pt, hanging: 24pt }]\n",
        "}\n",
        "---\n",
        "@list(numbering: numbering.refs_num) {\n",
        "  @item[@bookmark(\"item_1\")[第一条列表项]]\n",
        "  @item[@bookmark(\"item_2\")[第二条列表项]]\n",
        "}\n",
        "@p[\n",
        "  文本：@word.ref(\"item_1\")；\n",
        "  相对编号：@word.ref(\"item_1\", mode: .number)；\n",
        "  无上下文编号：@word.ref(\"item_1\", mode: .number_no_context)；\n",
        "  完整编号：@word.ref(\"item_1\", mode: .number_full)；\n",
        "  去括号编号：@word.ref(\"item_1\", mode: .number, suppress_non_delimiters: true)；\n",
        "  无超链编号：@word.ref(\"item_2\", mode: .number, hyperlink: false)。\n",
        "]\n",
    );

    let loader = InMemoryModuleLoader::new();
    let bytes1 = build_with_loader(source, &loader)?;
    let bytes2 = build_with_loader(source, &loader)?;
    assert_eq!(bytes1, bytes2, "word.ref modes must be deterministic");
    validate_ooxml(&bytes1)?;

    let doc_xml = read_zip_part(&bytes1, "word/document.xml")?;
    let settings_xml = read_zip_part(&bytes1, "word/settings.xml")?;
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark1 \\h \""));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark1 \\r \\h \""));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark1 \\n \\h \""));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark1 \\w \\h \""));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark1 \\r \\t \\h \""));
    assert!(doc_xml.contains("w:instr=\" REF DslBookmark2 \\r \""));

    // Invalid: `suppress_non_delimiters: true` without a paragraph-number mode
    let diags = Compiler::new()
        .check("@bookmark(\"a\")[X]\n@word.ref(\"a\", suppress_non_delimiters: true)\n")
        .expect_err("suppress_non_delimiters with mode: .text must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::InvalidFieldArgument)
    );
    Ok(())
}

#[test]
fn bibliography_native_list_mode_emits_word_numbering_and_live_ref_fields()
-> Result<(), Box<dyn Error>> {
    let refs_bib = concat!(
        "@article{ma2024,\n",
        "  author = {Ma, Jun and He, Yuting and Li, Feifei and Han, Lin},\n",
        "  title = {Segment anything in medical images},\n",
        "  journal = {Nature Communications},\n",
        "  year = {2024},\n",
        "  volume = {15},\n",
        "  pages = {654}\n",
        "}\n",
        "@article{yu2024,\n",
        "  author = {于红刚 and 王洛伟},\n",
        "  title = {上消化道内镜人工智能系统临床应用专家共识},\n",
        "  journal = {中华消化内镜杂志},\n",
        "  year = {2024},\n",
        "  volume = {41},\n",
        "  number = {2},\n",
        "  pages = {85--96}\n",
        "}\n",
        "@inproceedings{pogorelov2017,\n",
        "  author = {Pogorelov, Konstantin and Randel, Kristin},\n",
        "  title = {Kvasir dataset},\n",
        "  booktitle = {ACM MMSys},\n",
        "  year = {2017},\n",
        "  pages = {164--169}\n",
        "}\n",
    );
    let loader = InMemoryModuleLoader::new().with_file("refs.bib", refs_bib);

    let doc = concat!(
        "---\n",
        "style bib_p: paragraph { font: { family: \"Times New Roman\", size: 10.5pt } }\n",
        "bibliography {\n",
        "  source: \"refs.bib\"\n",
        "  style: .gb_t_7714\n",
        "  superscript: true\n",
        "  compress: true\n",
        "  links: true\n",
        "  numbering: .native_list\n",
        "}\n",
        "---\n",
        "# 正文\n",
        "单条引用@cite(\"ma2024\")，连续范围引用@cite(\"ma2024\", \"yu2024\", \"pogorelov2017\")，行内单条@cite(\"yu2024\", mode: .inline)。\n",
        "# 参考文献\n",
        "@bibliography(entry_style: styles.bib_p)\n",
    );

    let bytes1 = build_with_loader(doc, &loader)?;
    let bytes2 = build_with_loader(doc, &loader)?;
    assert_eq!(
        bytes1, bytes2,
        "native_list bibliography must be deterministic"
    );
    validate_ooxml(&bytes1)?;

    let doc_xml = read_zip_part(&bytes1, "word/document.xml")?;
    let num_xml = read_zip_part(&bytes1, "word/numbering.xml")?;
    let settings_xml = read_zip_part(&bytes1, "word/settings.xml")?;

    // 1. Word numbering.xml has `[%1]` decimal list with 24pt (480 twips) hanging indent
    assert!(num_xml.contains("<w:numFmt w:val=\"decimal\"/>"));
    assert!(num_xml.contains("<w:lvlText w:val=\"[%1]\"/>"));
    assert!(num_xml.contains("w:hanging=\"480\""));

    // 2. Bibliography paragraphs use native `<w:numPr>` + entry style + bookmark, NOT literal `[1]` text
    assert!(doc_xml.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>"));
    assert!(doc_xml.contains("<w:bookmarkStart w:id=\"0\" w:name=\"DslBookmark1\"/>"));
    assert!(doc_xml.contains("Ma J, He Y, Li F, et al. Segment anything in medical images[J]."));
    assert!(
        !doc_xml.contains("<w:t>[1]</w:t><w:tab/>"),
        "native_list entries must rely on Word numbering rather than literal `[1]\\t` runs"
    );

    // 3. Single plain citation emits native `REF DslBookmark1 \r \h` with superscript cached `[1]`
    assert!(
        doc_xml.contains(" REF DslBookmark1 \\r \\h "),
        "single citation must emit REF \\r \\h:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("<w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>[1]</w:t>"),
        "single superscript citation must preserve superscript cached `[1]`"
    );

    // 4. Multi-citation range `[1-3]` emits `REF DslBookmark1 \r \t \h` .. `-` .. `REF DslBookmark3 \r \t \h`
    assert!(
        doc_xml.contains(" REF DslBookmark1 \\r \\t \\h "),
        "range start must emit REF \\r \\t \\h:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains(" REF DslBookmark3 \\r \\t \\h "),
        "range end must emit REF \\r \\t \\h:\n{doc_xml}"
    );

    // 5. `updateFields` enabled so Word refreshes REF fields on open / F9
    assert!(settings_xml.contains("<w:updateFields w:val=\"true\"/>"));

    // 6. `links: false` omits `\h` while still emitting live `REF \r`
    let no_links_doc = concat!(
        "---\n",
        "bibliography { source: \"refs.bib\", style: .gb_t_7714, links: false, numbering: .native_list }\n",
        "---\n",
        "单条@cite(\"ma2024\")与范围@cite(\"ma2024\", \"yu2024\", \"pogorelov2017\")。\n",
        "@bibliography()\n",
    );
    let no_links_bytes = build_with_loader(no_links_doc, &loader)?;
    validate_ooxml(&no_links_bytes)?;
    let no_links_xml = read_zip_part(&no_links_bytes, "word/document.xml")?;
    assert!(no_links_xml.contains(" REF DslBookmark1 \\r </w:instrText>"));
    assert!(no_links_xml.contains(" REF DslBookmark3 \\r \\t </w:instrText>"));
    assert!(!no_links_xml.contains("\\h"));

    // 7. Invalid: `numbering: .native_list` with non-numeric author-year style (`.apa`)
    let inputs = InputValues::new();
    let diags = Compiler::new()
        .check_with_modules(
            "---\nbibliography { source: \"refs.bib\", style: .apa, numbering: .native_list }\n---\n@cite(\"ma2024\")\n@bibliography()\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader,
        )
        .expect_err("native_list with .apa must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code() == DiagnosticCode::InvalidBibliographyProperty)
    );
    Ok(())
}

#[test]
fn settings_captions_equation_style_applies_to_numbered_equations() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "style eq_default: paragraph {\n",
        "  font: { family: \"Times New Roman\", size: 12pt }\n",
        "  spacing: { before: 0pt, after: 0pt, line: { multiple: 1 } }\n",
        "}\n",
        "style eq_override: paragraph {\n",
        "  font: { family: \"Times New Roman\", size: 14pt }\n",
        "}\n",
        "settings {\n",
        "  captions: {\n",
        "    equation: {\n",
        "      prefix: \"(\",\n",
        "      suffix: \")\",\n",
        "      chapter_level: 1,\n",
        "      chapter_separator: \"-\",\n",
        "      style: styles.eq_default,\n",
        "    },\n",
        "  }\n",
        "}\n",
        "---\n",
        "# 第 1 章 绪论\n",
        "@math(number: .auto, label: \"eq_auto\") { E = mc^2 }\n",
        "@math(number: .auto, style: styles.eq_override) { a^2 + b^2 = c^2 }\n",
        "$$x + y = z$$\n",
    );
    let loader = InMemoryModuleLoader::new();
    let bytes1 = build_with_loader(source, &loader)?;
    let bytes2 = build_with_loader(source, &loader)?;
    assert_eq!(bytes1, bytes2);
    validate_ooxml(&bytes1)?;

    let doc_xml = read_zip_part(&bytes1, "word/document.xml")?;
    let styles_xml = read_zip_part(&bytes1, "word/styles.xml")?;
    assert!(styles_xml.contains("w:styleId=\"DslParagraph1\""));
    assert!(styles_xml.contains("w:styleId=\"DslParagraph2\""));
    assert!(
        doc_xml.contains("<w:pStyle w:val=\"DslParagraph1\"/>"),
        "numbered equation must inherit settings.captions.equation.style:\n{doc_xml}"
    );
    assert!(
        doc_xml.contains("<w:pStyle w:val=\"DslParagraph2\"/>"),
        "explicit @math(style:) must override settings.captions.equation.style:\n{doc_xml}"
    );
    Ok(())
}
