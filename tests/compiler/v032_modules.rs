use std::error::Error;
use std::fs;
use std::io::{Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use tempfile::tempdir;
use word_dsl::{
    AssetStore, BuildError, Compiler, DiagnosticCode, FileSystemModuleLoader, InMemoryModuleLoader,
    InputValues,
};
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

#[test]
fn imported_templates_share_styles_presets_numberings_enums_callables_sections_and_children()
-> Result<(), Box<dyn Error>> {
    let template = concat!(
        "---\n",
        "settings {\n",
        "  east_asia_layout: true\n",
        "  default_tab_stop: 21pt\n",
        "}\n",
        "theme {\n",
        "  primary: #1F4E79\n",
        "  fonts: { major: \"SimHei\", minor: \"SimSun\" }\n",
        "}\n",
        "style word.styles.normal: paragraph {\n",
        "  font: { family: \"SimSun\", size: 12pt }\n",
        "}\n",
        "style body_cn: paragraph {\n",
        "  font: { family: \"SimSun\", size: 12pt }\n",
        "  indentation: { first_line: 24pt }\n",
        "}\n",
        "style code_inline: character {\n",
        "  font: { family: \"Consolas\", size: 10pt }\n",
        "}\n",
        "numbering refs_num {\n",
        "  levels: [\n",
        "    { format: .decimal, text: \"[%1]\", indent: 7.4mm, hanging: 7.4mm }\n",
        "  ]\n",
        "}\n",
        "data_store doc_meta {\n",
        "  item_id: \"11111111-2222-3333-4444-555555555555\"\n",
        "  xml: \"<meta><dept>CS</dept></meta>\"\n",
        "}\n",
        "preset thesis_page: page {\n",
        "  size: .a4\n",
        "  margin: { top: 25mm, bottom: 25mm, left: 25mm, right: 25mm }\n",
        "  header_distance: 15mm\n",
        "  footer_distance: 17.5mm\n",
        "}\n",
        "preset thesis_grid: doc_grid {\n",
        "  type: .lines\n",
        "  line_pitch: 15.6pt\n",
        "}\n",
        "enum Classification { open, internal }\n",
        "let university = \"哈尔滨工程大学\"\n",
        "fn classify_label(c: Classification) -> string = match c {\n",
        "  .open => \"公开\",\n",
        "  .internal => \"内部\",\n",
        "}\n",
        "component badge(text: string) -> inline [\n",
        "  @span(style: styles.code_inline)[@text]\n",
        "]\n",
        "component cover(title: string, level: Classification) -> blocks {\n",
        "  @section(page: presets.thesis_page, doc_grid: presets.thesis_grid) {\n",
        "    @p(style: styles.body_cn)[@university — @title (@classify_label(level))]\n",
        "  }\n",
        "}\n",
        "component chapter_section(header_text: string) -> blocks {\n",
        "  @section(page: presets.thesis_page, doc_grid: presets.thesis_grid, break_type: .next_page) {\n",
        "    @header(kind: .default) { @p[@header_text] }\n",
        "    @children\n",
        "  }\n",
        "}\n",
        "---\n",
    );

    // Pure-markup chapter inheriting `heu` and `params` from caller (`main.wdsl`)
    let ch1 = concat!(
        "# 第一章 绪论\n",
        "@p(style: heu.styles.body_cn)[研究背景见 @bookmark(\"intro_bm\")[引言] 与 @heu.badge(\"OMML\")，所属高校 @heu.university，密级 @heu.classify_label(params.cls)。]\n",
        "@math(number: \"(1-1)\", label: \"eq_1_1\") { E = mc^2 }\n",
    );

    // Standalone chapter with its own `import` preamble (deduplicated against main's import)
    let ch2 = concat!(
        "---\n",
        "import \"../templates/heu.wdsl\" as tpl\n",
        "---\n",
        "# 第二章 方法\n",
        "@p(style: tpl.styles.body_cn)[回顾 @word.ref(\"intro_bm\") 及式 @word.ref(\"eq_1_1\")。]\n",
        "@match params.cls {\n",
        "  tpl.Classification.open => { @p(style: tpl.styles.body_cn)[公开发布版本] }\n",
        "  tpl.Classification.internal => { @p(style: tpl.styles.body_cn)[内部评审版本] }\n",
        "}\n",
        "@list(numbering: tpl.numbering.refs_num) {\n",
        "  @item[参考文献一]\n",
        "}\n",
        "@sdt.plain_text(store: tpl.data_stores.doc_meta, xpath: \"/meta/dept\")[CS]\n",
    );

    let main = concat!(
        "---\n",
        "import \"templates/heu.wdsl\" as heu\n",
        "metadata {\n",
        "  title: \"模块化论文测试\"\n",
        "  author: [\"作者\"]\n",
        "  language: \"zh-CN\"\n",
        "}\n",
        "params {\n",
        "  title: string = \"多文件模块系统\"\n",
        "  cls: heu.Classification = heu.Classification.open\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @heu.cover(params.title, params.cls)\n",
        "  @heu.chapter_section(\"第一章页眉\") {\n",
        "    @include(\"chapters/ch1.wdsl\")\n",
        "  }\n",
        "  @section(page: heu.thesis_page, doc_grid: heu.presets.thesis_grid, break_type: .next_page) {\n",
        "    @include \"chapters/ch2.wdsl\"\n",
        "  }\n",
        "}\n",
    );

    let loader = InMemoryModuleLoader::new()
        .with_file("templates/heu.wdsl", template)
        .with_file("chapters/ch1.wdsl", ch1)
        .with_file("chapters/ch2.wdsl", ch2);

    let compiler = Compiler::new();
    let inputs = InputValues::new();
    let first = compiler
        .build_with_modules(
            main,
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    let second = compiler
        .build_with_modules(
            main,
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();

    assert_eq!(
        first, second,
        "multi-file DOCX build must be byte-deterministic"
    );
    validate_ooxml(&first)?;

    let doc_xml = read_zip_part(&first, "word/document.xml")?;
    assert!(doc_xml.contains("哈尔滨工程大学"));
    assert!(doc_xml.contains("多文件模块系统"));
    assert!(doc_xml.contains("公开"));
    assert!(doc_xml.contains("第一章 绪论"));
    assert!(doc_xml.contains("OMML"));
    assert!(doc_xml.contains("m:oMath"));
    assert!(doc_xml.contains("第二章 方法"));
    assert!(doc_xml.contains("公开发布版本"));
    assert!(doc_xml.contains("参考文献一"));
    assert!(doc_xml.contains("w:dataBinding"));
    assert!(doc_xml.contains("w:docGrid"));

    let header_xml = read_zip_part(&first, "word/header1.xml")?;
    assert!(header_xml.contains("第一章页眉"));

    let settings_xml = read_zip_part(&first, "word/settings.xml")?;
    assert!(settings_xml.contains("defaultTabStop"));

    let styles_xml = read_zip_part(&first, "word/styles.xml")?;
    assert!(styles_xml.contains("body_cn"));
    assert!(styles_xml.contains("code_inline"));
    Ok(())
}

#[test]
fn singleton_inheritance_local_override_diamond_and_sibling_conflict() -> Result<(), Box<dyn Error>>
{
    let base = "---\nsettings { default_tab_stop: 21pt }\nstyle word.styles.normal: paragraph { font: { size: 12pt } }\n---\n";
    let a_extends =
        "---\nimport \"base.wdsl\" as b\nstyle a_p: paragraph { font: { bold: true } }\n---\n";
    let b_extends =
        "---\nimport \"base.wdsl\" as b\nstyle b_p: paragraph { font: { italic: true } }\n---\n";

    // 1. Diamond import of the same base singleton compiles cleanly.
    let diamond_main = concat!(
        "---\n",
        "import \"a.wdsl\" as a\n",
        "import \"b.wdsl\" as b\n",
        "---\n",
        "@p(style: a.styles.a_p)[A]\n",
        "@p(style: b.styles.b_p)[B]\n",
    );
    let diamond_loader = InMemoryModuleLoader::new()
        .with_file("base.wdsl", base)
        .with_file("a.wdsl", a_extends)
        .with_file("b.wdsl", b_extends);
    let bytes = Compiler::new()
        .build_with_modules(
            diamond_main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &diamond_loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    validate_ooxml(&bytes)?;

    // 2. Conflicting sibling imports without local override report WD2007 and never write.
    let conflict_loader = InMemoryModuleLoader::new()
        .with_file("a.wdsl", "---\nsettings { default_tab_stop: 21pt }\n---\n")
        .with_file("b.wdsl", "---\nsettings { default_tab_stop: 28pt }\n---\n");
    let conflict_main = "---\nimport \"a.wdsl\" as a\nimport \"b.wdsl\" as b\n---\n@p[Hi]\n";
    let err = Compiler::new()
        .build_with_modules(
            conflict_main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &conflict_loader,
            Cursor::new(Vec::new()),
        )
        .expect_err("sibling conflicting settings must fail");
    let BuildError::InvalidSource(failure) = err else {
        panic!("expected InvalidSource");
    };
    assert!(failure.into_output().into_inner().is_empty());
    let codes: Vec<_> = Compiler::new()
        .check_with_modules(
            conflict_main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &conflict_loader,
        )
        .expect_err("check must fail")
        .into_iter()
        .map(|d| d.code())
        .collect();
    assert_eq!(codes, vec![DiagnosticCode::ConflictingImportedDeclaration]);

    // 3. Adding a local `settings` override resolves the sibling conflict cleanly.
    let override_main = concat!(
        "---\n",
        "import \"a.wdsl\" as a\n",
        "import \"b.wdsl\" as b\n",
        "settings { default_tab_stop: 36pt }\n",
        "---\n",
        "@p[Resolved]\n",
    );
    let resolved = Compiler::new()
        .build_with_modules(
            override_main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &conflict_loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    validate_ooxml(&resolved)?;
    let settings_xml = read_zip_part(&resolved, "word/settings.xml")?;
    assert!(settings_xml.contains("720"));
    Ok(())
}

#[test]
fn nested_children_components_preserve_caller_lexical_scope_and_locals()
-> Result<(), Box<dyn Error>> {
    let ui = concat!(
        "---\n",
        "let label = \"from-ui\"\n",
        "component inner(tag: string) -> blocks {\n",
        "  @p[Inner:@tag:@label]\n",
        "  @children\n",
        "}\n",
        "component outer() -> blocks {\n",
        "  @inner(\"nested\") {\n",
        "    @children\n",
        "  }\n",
        "}\n",
        "---\n",
    );
    let main = concat!(
        "---\n",
        "import \"ui.wdsl\" as ui\n",
        "let label = \"from-main\"\n",
        "let items = [\"alpha\", \"beta\"]\n",
        "---\n",
        "@for item in items {\n",
        "  @ui.outer {\n",
        "    @p[Item:@item:@label]\n",
        "  }\n",
        "}\n",
    );
    let loader = InMemoryModuleLoader::new().with_file("ui.wdsl", ui);
    let bytes = Compiler::new()
        .build_with_modules(
            main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    validate_ooxml(&bytes)?;
    let doc_xml = read_zip_part(&bytes, "word/document.xml")?;
    assert!(doc_xml.contains("Inner:nested:from-ui"));
    assert!(doc_xml.contains("Item:alpha:from-main"));
    assert!(doc_xml.contains("Item:beta:from-main"));
    Ok(())
}

#[test]
fn module_errors_and_cycles_fail_cleanly_with_stable_codes_and_child_files() {
    let compiler = Compiler::new();
    let inputs = InputValues::new();

    // Missing module (WD2001)
    let empty = InMemoryModuleLoader::new();
    let diags = compiler
        .check_with_modules(
            "---\nimport \"missing.wdsl\" as m\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("missing module must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::ModuleLoadFailed);

    // Path traversal escape (WD2001)
    let diags = compiler
        .check_with_modules(
            "---\nimport \"../escape.wdsl\" as e\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("path escape must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::ModuleLoadFailed);

    // Import cycle (WD2002)
    let cycle_loader = InMemoryModuleLoader::new()
        .with_file("a.wdsl", "---\nimport \"b.wdsl\" as b\n---\n")
        .with_file("b.wdsl", "---\nimport \"a.wdsl\" as a\n---\n");
    let diags = compiler
        .check_with_modules(
            "---\nimport \"a.wdsl\" as a\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &cycle_loader,
        )
        .expect_err("import cycle must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::ModuleCycle);
    assert!(diags[0].message().contains("a.wdsl -> b.wdsl -> a.wdsl"));

    // Include cycle (WD2002)
    let inc_cycle = InMemoryModuleLoader::new()
        .with_file("ch1.wdsl", "@include(\"ch2.wdsl\")\n")
        .with_file("ch2.wdsl", "@include \"ch1.wdsl\"\n");
    let diags = compiler
        .check_with_modules(
            "@include(\"ch1.wdsl\")\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &inc_cycle,
        )
        .expect_err("include cycle must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::ModuleCycle);

    // Duplicate alias (WD2003) & reserved alias (WD2004)
    let dummy = InMemoryModuleLoader::new().with_file("t.wdsl", "---\n---\n");
    let diags = compiler
        .check_with_modules(
            "---\nimport \"t.wdsl\" as dup\nimport \"t.wdsl\" as dup\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &dummy,
        )
        .expect_err("duplicate alias must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::DuplicateImportAlias);

    let diags = compiler
        .check_with_modules(
            "---\nimport \"t.wdsl\" as styles\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &dummy,
        )
        .expect_err("reserved alias must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::InvalidImportAlias);

    // Duplicate preset (WD2008), invalid preset kind (WD2009), unknown preset (WD2010)
    let diags = compiler
        .check_with_modules(
            "---\npreset p: page { size: .a4, margin: 20mm }\npreset p: page { size: .a4, margin: 20mm }\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("duplicate preset must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::DuplicatePreset);

    let diags = compiler
        .check_with_modules(
            "---\npreset bad: table { size: .a4 }\n---\n@p[x]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("invalid preset kind must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::InvalidPresetKind);

    let diags = compiler
        .check_with_modules(
            "@section(page: presets.missing) { @p[x] }\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("unknown preset must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::UnknownPreset);

    // `@children` outside component (WD2012)
    let diags = compiler
        .check_with_modules(
            "@children\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("@children outside component must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::ChildrenOutsideComponent);

    // Unexpected `{ ... }` body on component without `@children` (WD2013)
    let diags = compiler
        .check_with_modules(
            "---\ncomponent box() -> blocks { @p[hi] }\n---\n@box() { @p[extra] }\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("unexpected component body must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::UnexpectedComponentBody);

    // Unknown import alias (WD2015)
    let diags = compiler
        .check_with_modules(
            "@p(style: ghost.styles.body)[hi]\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &empty,
        )
        .expect_err("unknown import alias must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::UnknownImportAlias);

    // Child-file semantic error carries exact relative file name
    let bad_child = InMemoryModuleLoader::new()
        .with_file("chapters/bad.wdsl", "@p(style: styles.nope)[Oops]\n");
    let diags = compiler
        .check_with_modules(
            "@include(\"chapters/bad.wdsl\")\n",
            Some("main.wdsl"),
            &inputs,
            &EmptyAssets,
            &bad_child,
        )
        .expect_err("child file error must fail");
    assert_eq!(diags[0].code(), DiagnosticCode::UnknownStyle);
    assert_eq!(diags[0].file(), Some("chapters/bad.wdsl"));
}

#[test]
fn filesystem_module_loader_jails_paths_and_reads_nested_subdirectories()
-> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    fs::create_dir_all(dir.path().join("templates"))?;
    fs::create_dir_all(dir.path().join("chapters"))?;
    fs::write(
        dir.path().join("templates/base.wdsl"),
        "---\nstyle lead: paragraph { font: { bold: true } }\n---\n",
    )?;
    fs::write(
        dir.path().join("chapters/ch1.wdsl"),
        "---\nimport \"../templates/base.wdsl\" as b\n---\n@p(style: b.styles.lead)[From disk]\n",
    )?;
    let main = "@include(\"chapters/ch1.wdsl\")\n";
    fs::write(dir.path().join("main.wdsl"), main)?;

    let loader = FileSystemModuleLoader::new(dir.path())?;
    let bytes = Compiler::new()
        .build_with_modules(
            main,
            Some("main.wdsl"),
            &InputValues::new(),
            &EmptyAssets,
            &loader,
            Cursor::new(Vec::new()),
        )?
        .into_output()
        .into_inner();
    validate_ooxml(&bytes)?;
    let xml = read_zip_part(&bytes, "word/document.xml")?;
    assert!(xml.contains("From disk"));
    Ok(())
}
