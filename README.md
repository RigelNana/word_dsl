<a id="readme-top"></a>

<div align="center">

# word-dsl

**Write Word documents as code.** A typed, Markdown-like `.wdsl` compiler written in Rust that emits native, byte-deterministic `.docx` files (with one-command PDF export).

[![CI](https://img.shields.io/github/actions/workflow/status/RigelNana/word_dsl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=CI)](https://github.com/RigelNana/word_dsl/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/RigelNana/word_dsl?style=flat-square&logo=github)](https://github.com/RigelNana/word_dsl/releases)
[![Rust 2024](https://img.shields.io/badge/Rust-2024-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![unsafe forbid](https://img.shields.io/badge/unsafe-forbid-16a34a?style=flat-square)](Cargo.toml)
[![Neovim LSP + Tree-sitter](https://img.shields.io/badge/Neovim-LSP%20%2B%20Tree--sitter-57A143?style=flat-square&logo=neovim&logoColor=white)](editors/nvim/README.md)
[![GitHub stars](https://img.shields.io/github/stars/RigelNana/word_dsl?style=flat-square&logo=github)](https://github.com/RigelNana/word_dsl/stargazers)
[![GitHub last commit](https://img.shields.io/github/last-commit/RigelNana/word_dsl?style=flat-square)](https://github.com/RigelNana/word_dsl/commits/main)

**English** · [简体中文](README.zh-CN.md)

[Quick Start](#quick-start) · [Extract from DOCX](#start-from-an-existing-word-template) · [Features](#feature-highlights) · [Comparison](#comparison) · [Neovim Plugin](editors/nvim/README.md) · [Language Spec](docs/dsl-language-design.md) · [Changelog](CHANGELOG.md)

</div>

<br />

When the final deliverable has to be `.docx` — theses, technical reports, proposals, contracts, or data-driven business documents — you shouldn't have to fight style drift, broken headers, and manual numbering in a GUI. `word-dsl` brings Git, Neovim, LaTeX math, BibTeX, and typed reusable templates to native Microsoft Word output.

```mermaid
flowchart LR
  Tpl["Existing .docx Template"] -- "word-dsl extract" --> Src["*.wdsl Source"]
  Data["params.json / .bib / Images"] --> Comp["word-dsl Compiler"]
  Src --> Comp
  Comp -- "word-dsl build" --> Docx["Native Deterministic .docx"]
  Docx -. "--pdf" .-> Pdf["PDF Preview / Print"]
```

---

## Why `word-dsl`

- **Scaffold from existing `.docx` templates in seconds**: `word-dsl extract` reverse-extracts page layouts, document grids, built-in styles, and headers/footers from institutional or corporate Word templates into a clean, compilable `.wdsl` skeleton.
- **True native Word output**: LaTeX math compiles directly into native **OMML** editable inside Word and WPS; native `SEQ` / `STYLEREF` / `TOC` / `REF` fields, multilevel heading numbering, footnotes, comments, tracked changes, and content controls come built in.
- **First-class academic & East Asian typography**: Full Chinese type sizes (`.初号`–`.八号`), `doc_grid`, line-unit spacing, `<w:fitText>` distributed alignment, vertical spine textboxes, bilingual GB/T 7714-2015 / IEEE / APA / MLA / Chicago citations, and reusable three-line academic tables.
- **Zero-boilerplate prose, strongly typed templates**: Write body copy like Markdown (`prose_style` eliminates repetitive `@p` wrappers), declare styles, params, pure functions, components, and multi-file modules inside `--- ... ---`, catch mistakes at compile time, and get byte-identical `.docx` artifacts across runs.
- **Complete modern toolchain**: Single Rust binary (`build` / `extract` / `check` / `fmt` / `lsp`), Zig-style live progress tree, full-featured LSP, built-in Tree-sitter grammar (with LaTeX & `@code` injections), and a zero-dependency official Neovim plugin.

---

## Quick Start

### 1. Install

Download a prebuilt binary for Linux, macOS, or Windows from [GitHub Releases](https://github.com/RigelNana/word_dsl/releases), or build from source with a stable Rust toolchain:

```bash
git clone https://github.com/RigelNana/word_dsl.git
cd word_dsl
cargo install --path .
word-dsl --version
```

### 2. Write your first document

Create `hello.wdsl`:

```wdsl
---
metadata {
  title: "Hello word-dsl"
  author: ["Ada"]
  language: "en-US"
}

style word.styles.normal: paragraph {
  font: { family: { ascii: "Times New Roman", east_asia: "SimSun" }, size: 12pt }
  spacing: { line: { multiple: 1.35 } }
}
---

# Hello word-dsl

Write Word documents with **Markdown-like** ergonomics, native inline math $E = mc^2$, and numbered display equations:

@math(number: "(1)", label: "eq_euler") {
  e^{i\pi} + 1 = 0
}

@code(lang: "rust", title: "src/main.rs", line_numbers: true, highlight_lines: [2]) {
  fn main() {
      println!("Hello from word-dsl!");
  }
}

- Typed styles, components, and multi-file modules
- Native OMML equations editable directly in Word and WPS
- Byte-deterministic, OOXML-schema-validated .docx output

@p(alignment: .center)[See @link(bookmark: "eq_euler")[Eq. (1)] — ordinary currency like $50–$100 stays literal.]
```

### 3. Build, export PDF, check, and format

```bash
# Compile to hello.docx (shorthand: `word-dsl hello.wdsl`)
word-dsl build hello.wdsl -o hello.docx

# Compile .docx and export PDF via local WPS / LibreOffice
word-dsl build hello.wdsl --pdf

# Run the full compiler pipeline without writing a file (supports --format json)
word-dsl check hello.wdsl

# Lossless, idempotent CST formatting (compiled .docx bytes remain identical)
word-dsl fmt hello.wdsl
```

---

## Start from an Existing Word Template

Most universities and enterprises already ship an official `.docx` template. Extract its layout rules directly with `word-dsl extract` (alias: `word-dsl scaffold`):

```bash
# Extract a complete, immediately compilable .wdsl skeleton
word-dsl extract school_template.docx -o template.wdsl

# Extract only the preamble (styles & presets) for `import` in your main document
word-dsl extract school_template.docx --template-only -o template.wdsl
```

Automatically extracted and canonically formatted:

- Document metadata and East Asian typography `settings` (punctuation compression, `east_asia_layout`, default tab stops, languages)
- Page sizes, margins, gutters, and `doc_grid` presets
- `word.styles.normal`, `heading1..9`, `toc1..9`, plus active custom paragraph/character styles
- Multi-section layouts, page numbering formats, and default/first/even headers & footers

> [!TIP]
> Useful extraction flags: `--all-styles` (include unused custom styles), `--all-sections` (preserve consecutive identical sections verbatim), `--no-chinese-sizes` (always emit numeric `pt` sizes), `--stdout`, and `--format json`.

---

## Feature Highlights

### 1. Academic Typography & Multi-File Modules

Separate page presets, document grids, styles, and chapter containers into a shared template module while keeping chapter files pure prose with zero `@p` boilerplate:

```wdsl
// templates/thesis.wdsl
---
settings {
  east_asia_layout: true
  default_tab_stop: 21pt
  math: { font: "Cambria Math", nary_limits: .under_over }
}

preset thesis_page: page {
  size: .a4
  margin: { top: 28mm, right: 25mm, bottom: 28mm, left: 25mm }
}

preset thesis_grid: doc_grid {
  type: .lines
  line_pitch: 20.1pt
  char_space: 4096
}

style word.styles.normal: paragraph {
  font: { family: { ascii: "Times New Roman", east_asia: "宋体" }, size: .小四 }
  spacing: { line: { exact: 22pt } }
}

style body_text: paragraph {
  based_on: word.styles.normal
  alignment: .justified
  indentation: { first_line_chars: 2.0 }
}

style quote_text: paragraph {
  based_on: word.styles.normal
  indentation: { start_chars: 2.0, end_chars: 2.0 }
}

component chapter_section() -> blocks {
  @section(
    page: presets.thesis_page,
    doc_grid: presets.thesis_grid,
    break_type: .next_page,
    prose_style: styles.body_text,
  ) {
    @header(.default) {
      @p(alignment: .center)[@word.style_ref(word.styles.heading1)]
    }
    @footer(.default) {
      @p(alignment: .center)[Page @word.page() of @word.pages()]
    }
    @children
  }
}
---
```

```wdsl
// main.wdsl
---
import "templates/thesis.wdsl" as tpl

metadata { title: "Graduate Thesis", author: ["Ada"], language: "en-US" }
---

@document {
  @tpl.chapter_section { @include "chapters/ch1.wdsl" }
  @tpl.chapter_section { @include "chapters/ch2.wdsl" }
}
```

```wdsl
// chapters/ch1.wdsl (plain prose automatically inherits body_text)
# Chapter 1 Introduction

This chapter introduces the research background and core contributions.

@prose(tpl.styles.quote_text) {
  Switch paragraph style locally inside any prose scope without starting a new section.
}
```

### 2. Native OMML Math

A built-in pure-Rust LaTeX parser compiles directly to native Word `<m:oMath>` / `<m:oMathPara>`, supporting fractions, radicals, n-ary operators, stretchy delimiters, matrices, `cases`, `aligned`, `\boxed`, and full STEM symbol tables:

```wdsl
// Inline math (two equivalent forms)
Color error is $\Delta E = \sqrt{(\Delta L^*)^2 + (\Delta a^*)^2 + (\Delta b^*)^2}$, or @math[\alpha + \beta = \gamma].

// Centered display equation
$$
\int_{-\infty}^{+\infty} e^{-x^2} \, dx = \sqrt{\pi}
$$

// Numbered equation: computes center + right tab stops from section width and registers a cross-ref bookmark
@math(number: .auto, label: "eq_dv", size: 12pt) {
  D_v = \frac{1}{|M|} \sum_{i \in M} \left| V_{\mathrm{rep}}(i) - V_{\mathrm{ori}}(i) \right|
}

// Data-driven dynamic math (works inside @for / @if / @component)
@for eq in params.equations {
  @math(expr: eq)
}
```

> [!NOTE]
> Block `@math` automatically applies single adaptive line spacing and resets first-line indentation, so tall matrices and fractions never clip even when `Normal` uses exact line spacing (such as `22pt`).

### 3. Citations, Auto-Numbered Captions & Reusable Three-Line Tables

Built-in BibTeX (`.bib`) and CSL-JSON (`.json`) support with **GB/T 7714-2015**, **IEEE**, **APA**, **MLA**, and **Chicago** formatting, paired with `@caption`, `@word.tof()` / `@word.tot()`, and declarative `style : table`:

```wdsl
---
bibliography {
  sources: ["refs.bib"]
  style: .ieee
  sort: .citation_order
  compress: true
  links: true
  numbering: .native_list  // Native Word numbered list + live REF \r \h fields (default: .static)
}

settings {
  captions: {
    figure: { prefix: "Figure ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    table: { prefix: "Table ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    equation: { prefix: "(", suffix: ")", chapter_level: 1, chapter_separator: "-" }
  }
}

style tbl_hdr: paragraph {
  font: { size: 10.5pt, bold: true }
  alignment: .center
}

style tbl_cell: paragraph {
  font: { size: 10.5pt }
  alignment: .center
}

style three_line: table {
  layout: .fixed
  width: 100%
  alignment: .center
  cell_margins: { top: 4pt, bottom: 4pt, left: 6pt, right: 6pt }
  borders: {
    top: { style: .single, size: 1.5pt, color: #000000 },
    bottom: { style: .single, size: 1.5pt, color: #000000 },
    left: { style: .none },
    right: { style: .none },
    inside_horizontal: { style: .none },
    inside_vertical: { style: .none },
  }
  header: {
    allow_split: false,
    vertical_alignment: .center,
    borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } },
    paragraph_style: styles.tbl_hdr,
  }
  row: {
    allow_split: false,
    vertical_alignment: .center,
    paragraph_style: styles.tbl_cell,
  }
}
---

@word.tof()
@word.tot()

# Chapter 1 Experiments

Prior work @cite("ma2024", "yu2024", "pogorelov2017") motivates our evaluation in @word.ref("tbl_metrics"):

@caption(.table, label: "tbl_metrics")[Benchmark Comparison]
@table(style: styles.three_line, columns: [40%, 30%, 30%]) {
  @thead {
    @cell[Method]
    @cell[IoU (%)]
    @cell[Dice (%)]
  }
  @row {
    @cell[Baseline]
    @cell[72.0]
    @cell[84.0]
  }
  @row {
    @cell[Ours]
    @cell[75.4]
    @cell[86.2]
  }
}

# References
@bibliography(style: .ieee)
```

> [!TIP]
> With `numbering: .native_list`, the reference list emits as a native Word `[%1]` numbered list and in-text citations become live `REF \r \h` fields — even if someone adds or removes references directly in Word and hits `F9`, all citations stay in sync.

### 4. Typst-Inspired Code Blocks (`@code`)

Restrained, print-ready native Word code cards with three built-in themes — `.light` (default off-white card, 0.5pt hairline border, Typst syntax palette), `.mono` (monochrome B&W print), and `.dark` — plus `source: "path/to/file.rs"` for external files:

```wdsl
@code(
  lang: "rust",
  theme: .light,
  title: "src/pipeline.rs",
  line_numbers: true,
  start_line: 10,
  highlight_lines: [11],
) {
  pub fn compile(source: &str) -> Vec<u8> {
      Compiler::new().build(source, Cursor::new(Vec::new())).unwrap().into_output().into_inner()
  }
}
```

### 5. Strongly Typed Parameters & Advanced Word Features

Inject typed JSON or Rust `InputValues` via `params`, combine `enum`, `option<T>`, `let`, pure `fn`, exhaustive `@match`, bounded `@for`, and list comprehensions, and access advanced native Word features directly:

```wdsl
---
enum Status { draft, approved }

params {
  title: string,
  status: Status = .approved,
  rows: list<{ name: string, score: decimal }>
}

fn pct(v: decimal) -> decimal = v * 100
---

# @params.title

@match params.status {
  .approved => { @p[Status: Approved] }
  .draft => { @p[Status: Draft] }
}

@for row in params.rows {
  @p[@row.name: @pct(row.score)%]
}

// Fixed-width distributed text (<w:fitText>) & explicit font symbol (<w:sym>)
@p[@span(fit_width: 48pt)[Date]: 2026-06-14  @symbol(font: "Wingdings 2", char: "F052") Public]

// Aspect-preserving single-dimension image scaling with keep-with-next
@image(source: "arch.png", size: { width: 140mm }, alignment: .center, keep_with_next: true, alt: "Architecture")

// Vertical rotated spine textbox
@textbox(
  width: 44pt, height: 670pt, x: 201pt, y: 6pt,
  text_direction: .vertical_rotated, vertical_alignment: .top,
  fill: #FFFFFF, border: { width: 0.75pt, color: #000000 },
) { @p[Thesis Title   Author   University] }

// Footnotes, comments, tracked revisions & content controls (with Custom XML data_store binding)
@p[Body@footnote { @p[Footnote detail] }, @comment(author: "Reviewer")[verify]{ @p[Add units] }, @del(author: "A")[old]@ins(author: "A")[new].]
```

See the full language & constructor reference in [`docs/dsl-language-design.md`](docs/dsl-language-design.md).

---

## Comparison

| Dimension | `word-dsl` | Manual Microsoft Word | Pandoc (`md -> docx`) | `python-docx` Scripts |
|---|---|---|---|---|
| **Git Workflow & Determinism** | Plain-text source + byte-identical `.docx` | Binary diffs, brittle formatting | Plain text, often needs post-processing | Imperative code mixing layout & copy |
| **1:1 Institutional & East Asian Layout** | Native Chinese sizes, `doc_grid`, `fitText`, per-section headers & `STYLEREF` | Click-heavy, drifts easily | Relies on external `reference.docx` & Lua filters | Requires manual raw XML for advanced layout |
| **Native OMML Math** | Built-in LaTeX → OMML with auto numbering & spacing safety | Manual equation & tab setup | Basic math; numbering needs filters | Manual OMML XML assembly |
| **Existing `.docx` Onboarding** | `word-dsl extract` generates a compilable skeleton | Edit template directly | Used as style reference only | Manual ZIP/XML reverse engineering |
| **Static Checks & Editor DX** | Strong types + full LSP + Tree-sitter | None | Limited | Runtime errors only |

---

## CLI & Editor Integration

### CLI Commands

```bash
word-dsl build <INPUT> [-o FILE] [--pdf[=FILE]] [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json] [--progress auto|always|never]
word-dsl extract <INPUT.docx> [-o FILE] [--template-only] [--all-styles] [--all-sections] [--no-chinese-sizes] [--stdout] [--format json]
word-dsl check <INPUT> [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json]
word-dsl fmt [--check | --stdout | --stdin] [FILES...]
word-dsl lsp
```

- `word-dsl <INPUT>` is shorthand for `word-dsl build <INPUT>`; `word-dsl scaffold` is an alias for `word-dsl extract`.
- Interactive terminals render a Zig-style staged progress tree and native `OSC 9;4` progress bar; CI and piped output automatically stay clean.
- Both `build` and in-place `fmt` replace files atomically via same-directory temp files; `--format json` emits versioned, cross-file diagnostics (`DIAGNOSTIC_JSON_SCHEMA_VERSION`) with byte offsets, line/column, and UTF-16 ranges.

### Official Neovim Plugin + Tree-sitter + LSP

The repository ships a zero-dependency Neovim plugin ([`editors/nvim/`](editors/nvim/README.md)) and custom Tree-sitter grammar ([`editors/tree-sitter-word-dsl/`](editors/tree-sitter-word-dsl/)):

- **One-command Tree-sitter setup**: Pre-generated C parser included (no Node.js required). Run `:WordDslInstallParser` inside Neovim or `bash editors/tree-sitter-word-dsl/build.sh` for dual-mode syntax highlighting, folds, indents, plus embedded LaTeX (`$...$` / `@math`) and dynamic `@code(lang: "...")` highlighting.
- **Full-featured `word-dsl lsp`**:
  - Live cross-file diagnostics (editing child chapters automatically resolves parent entry files and sibling `assets/` roots)
  - Context completions, hover docs, signature help (built-ins plus user `fn` / `component`), go-to-definition, references, safe rename (`prepareRename` / `rename`), and document highlights
  - **Inlay Hints**: Chinese type size `pt` conversions (`.小四` → `: 12pt`), cross-reference target previews, and BibTeX author/year citation previews
  - **Color swatches & picker** (`documentColor`), **clickable file/URL links** (`import` / `@include` / `bibliography` / `@image`), folding ranges, semantic tokens, and workspace symbols
- **Buffer commands**: `:WordDslBuild`, `:WordDslPdf`, `:WordDslCheck`, `:WordDslFormat`, `:WordDslInstallParser` with Quickfix integration.

<details>
<summary>Expand <code>lazy.nvim</code> quick setup</summary>

```lua
return {
  {
    "RigelNana/word_dsl",
    ft = { "word_dsl" },
    event = { "BufReadPre *.wdsl", "BufNewFile *.wdsl" },
    init = function()
      vim.filetype.add({
        extension = { wdsl = "word_dsl" },
      })
    end,
    config = function(plugin)
      vim.opt.rtp:append(plugin.dir .. "/editors/nvim")
      require("word_dsl").setup({})
    end,
  },
}
```

See [`editors/nvim/README.md`](editors/nvim/README.md) for local checkout setup, `conform.nvim`, and custom `asset_root` options.

</details>

---

## Embedding as a Rust Library

```rust
use std::io::Cursor;
use std::path::Path;
use word_dsl::{
    Compiler, DiagnosticReport, ExtractOptions, Extractor, FileSystemAssetStore, Formatter,
    InputValue, InputValues,
};

fn build_report(source: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // 1. Optional: reverse-extract a .wdsl scaffold from an existing Word template
    let _scaffold = Extractor::new(ExtractOptions::default())
        .extract_path(Path::new("official_template.docx"))?;

    // 2. Optional: canonically format source
    let formatted = Formatter::new().format(source);

    // 3. Pass typed inputs and compile to any Write + Seek sink
    let mut inputs = InputValues::new();
    inputs.insert("title", InputValue::String("Quarterly Report".to_owned()));
    let assets = FileSystemAssetStore::new("./assets")?;

    match Compiler::new().build_with_inputs(&formatted, &inputs, &assets, Cursor::new(Vec::new())) {
        Ok(success) => Ok(success.into_output().into_inner()),
        Err(err) => {
            if let Some(diags) = err.diagnostics() {
                let report = DiagnosticReport::new(Some("report.wdsl"), &formatted, diags);
                eprintln!("{}", report.to_json_pretty());
            }
            Err(err.into())
        }
    }
}
```

Multi-file compilation is supported via `FileSystemModuleLoader` / `InMemoryModuleLoader` (`build_with_modules` / `check_with_modules`), and the LSP server is embeddable via `LspServer::stdio()` or `LspServer::run(...)`.

---

## Architecture & Documentation

`word-dsl` compiles through explicit typed IR stages so syntax, types, cross-story references, table occupancy, and OOXML schema invariants are verified before a single byte is written:

```mermaid
flowchart LR
  S["Source / CST"] --> F["Typed Frontend"]
  F --> C["Core"]
  C --> H["HIR"]
  H --> M["MIR"]
  M --> L["LIR"]
  L --> E["Emitter (.docx)"]
```

<details>
<summary>Expand source directory map</summary>

| Path | Responsibility |
|---|---|
| `src/syntax/` | Dual-mode lexer, lossless `rowan` CST, and typed syntax facade |
| `src/module.rs` & `src/bib/` | Static multi-file module graph, cycle detection, BibTeX / CSL-JSON parsing & citation formatting |
| `src/math/` | Pure-Rust LaTeX parser, semantic math IR, and STEM symbol tables |
| `src/code_highlight.rs` | Typst-inspired multi-language lexer highlighting & themes (`.light` / `.mono` / `.dark`) |
| `src/frontend/` & `src/core/` | Parameter type system, pure evaluator, component expansion, table styles & academic reference resolution |
| `src/hir/` & `src/mir/` | Document stories/catalogs, Word normalization, unit conversion & table occupancy validation |
| `src/lower/` & `src/lir/` & `src/emit/` | Schema-ready OOXML / OMML lowering and byte-deterministic ZIP / XML emitter |
| `src/extract/` | Existing `.docx` template parser & `.wdsl` scaffold generator |
| `src/format/` & `src/lsp/` | Lossless idempotent CST formatter and cross-file stdio LSP server |
| `editors/tree-sitter-word-dsl/` & `editors/nvim/` | Tree-sitter grammar, injection queries & official Neovim plugin |

</details>

### Deep Dives

- [`docs/dsl-language-design.md`](docs/dsl-language-design.md) — Language syntax, constructors, and diagnostics
- [`docs/dsl-ir-architecture.md`](docs/dsl-ir-architecture.md) — Surface / Core / HIR / MIR / LIR architecture
- [`docs/ir-model-design.md`](docs/ir-model-design.md) — IR, catalog, story, field, and package models
- [`docs/word-ooxml-research.md`](docs/word-ooxml-research.md) — Word / OOXML capability matrix & references
- [`docs/rust-coding-guidelines.md`](docs/rust-coding-guidelines.md) — Repository Rust coding guidelines
- [`CHANGELOG.md`](CHANGELOG.md) — Full version history

---

## Contributing

Bug reports, real-world `.docx` template compatibility requests, and pull requests are welcome via [GitHub Issues](https://github.com/RigelNana/word_dsl/issues). Before submitting a PR, run the local checks:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features --locked
```

Integration tests validate emitted `.docx` archives against the full OOXML schema via `ooxmlsdk` and cover byte determinism, `extract` round-trips, CST formatter idempotency, and LSP protocol flows across Linux, macOS, and Windows.

<p align="right"><a href="#readme-top">⬆ Back to top</a></p>
