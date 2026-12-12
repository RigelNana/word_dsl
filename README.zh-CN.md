<a id="readme-top"></a>

<div align="center">

# word-dsl

**用代码写 Word。** 把强类型、接近 Markdown 的 `.wdsl` 源码编译为原生、字节级确定性的 `.docx`（并支持一键导出 PDF）。

[![CI](https://img.shields.io/github/actions/workflow/status/RigelNana/word_dsl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=CI)](https://github.com/RigelNana/word_dsl/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/RigelNana/word_dsl?style=flat-square&logo=github)](https://github.com/RigelNana/word_dsl/releases)
[![Rust 2024](https://img.shields.io/badge/Rust-2024-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![unsafe forbid](https://img.shields.io/badge/unsafe-forbid-16a34a?style=flat-square)](Cargo.toml)
[![Neovim LSP + Tree-sitter](https://img.shields.io/badge/Neovim-LSP%20%2B%20Tree--sitter-57A143?style=flat-square&logo=neovim&logoColor=white)](editors/nvim/README.md)
[![GitHub stars](https://img.shields.io/github/stars/RigelNana/word_dsl?style=flat-square&logo=github)](https://github.com/RigelNana/word_dsl/stargazers)
[![GitHub last commit](https://img.shields.io/github/last-commit/RigelNana/word_dsl?style=flat-square)](https://github.com/RigelNana/word_dsl/commits/main)

[English](README.md) · **简体中文**

[快速开始](#快速开始) · [模板逆向](#从现有-word-模板起步) · [核心特性](#核心特性一览) · [方案对比](#方案对比) · [Neovim 插件](editors/nvim/README.md) · [语言规范](docs/dsl-language-design.md) · [更新日志](CHANGELOG.md)

</div>

<br />

当最终交付物必须是 `.docx`——毕业论文、技术报告、标书、合同或数据驱动报表——你不必再在鼠标、格式刷和错乱的样式里消耗时间。`word-dsl` 让你用 Git、Neovim、LaTeX 公式、BibTeX 与组件化模板直接写出结构清晰、1:1 符合规范的原生 Word 文档。

```mermaid
flowchart LR
  Tpl["现有官方 .docx 模板"] -- "word-dsl extract" --> Src["*.wdsl 源码"]
  Data["params.json / .bib / 图片"] --> Comp["word-dsl 编译器"]
  Src --> Comp
  Comp -- "word-dsl build" --> Docx["原生确定性 .docx"]
  Docx -. "--pdf" .-> Pdf["PDF 预览 / 打印"]
```

---

## 为什么选择 `word-dsl`

- **现有 `.docx` 模板秒抽骨架**：`word-dsl extract` 直接从高校或企业官方 Word 模板逆向抽取页面、文档网格、内置样式与页眉页脚，生成干净可编译的 `.wdsl` 模板。
- **纯原生 Word 产出**：LaTeX 公式直接编译为 Word / WPS 可双击编辑的原生 **OMML**；原生支持 `SEQ` / `STYLEREF` / `TOC` / `REF` 域、多级标题编号、脚注、批注、修订与内容控件。
- **中文与学术排版一等公民**：完整中文字号（`.初号`–`.八号`）、文档网格 `doc_grid`、行单位段距、`fit_width` 分散对齐、竖排书脊文本框、双语 GB/T 7714-2015 / IEEE / APA 文献系统与可复用三线表。
- **零样板正文，强类型工程化**：正文像 Markdown 一样自然书写（`prose_style` 告别重复 `@p`），顶部 `--- ... ---` 集中声明样式、参数、纯函数、组件与多文件模块；错误在编译期精准拦截，相同输入永远产出逐字节一致的 `.docx`。
- **完整现代工具链**：Rust 单二进制（`build` / `extract` / `check` / `fmt` / `lsp`）、Zig 风格编译进度树、全功能 LSP、内置 Tree-sitter 语法（含 LaTeX / `@code` 多语言注入）与零依赖官方 Neovim 插件。

---

## 快速开始

### 1. 安装

可直接在 [GitHub Releases](https://github.com/RigelNana/word_dsl/releases) 下载 Linux / macOS / Windows 预编译二进制，或使用 Rust stable 工具链从源码安装：

```bash
git clone https://github.com/RigelNana/word_dsl.git
cd word_dsl
cargo install --path .
word-dsl --version
```

### 2. 写下第一个文档

创建 `hello.wdsl`：

```wdsl
---
metadata {
  title: "Hello word-dsl"
  author: ["Ada"]
  language: "zh-CN"
}

style word.styles.normal: paragraph {
  font: { family: { ascii: "Times New Roman", east_asia: "宋体" }, size: .小四 }
  spacing: { line: { multiple: 1.35 } }
}
---

# Hello word-dsl

用接近 **Markdown** 的语法编写 Word 文档，原生支持行内公式 $E = mc^2$ 与编号公式：

@math(number: "(1)", label: "eq_euler") {
  e^{i\pi} + 1 = 0
}

@code(lang: "rust", title: "src/main.rs", line_numbers: true, highlight_lines: [2]) {
  fn main() {
      println!("Hello from word-dsl!");
  }
}

- 强类型样式、组件与多文件模块
- Word / WPS 原生可编辑的 OMML 数学公式
- 字节级确定性、通过 OOXML Schema 校验的 .docx 输出

@p(alignment: .center)[引用 @link(bookmark: "eq_euler")[式 (1)]，普通金额 $50–$100 自动保持原样。]
```

### 3. 编译、导出 PDF、校验与格式化

```bash
# 编译为 hello.docx（可简写为 `word-dsl hello.wdsl`）
word-dsl build hello.wdsl -o hello.docx

# 编译 .docx 并直接调用本机 WPS / LibreOffice 导出 PDF
word-dsl build hello.wdsl --pdf

# 走完整编译管线校验，不落盘（CI 中可加 --format json）
word-dsl check hello.wdsl

# 无损幂等格式化源码（格式化前后编译产物字节完全一致）
word-dsl fmt hello.wdsl
```

---

## 从现有 Word 模板起步

高校、科研机构和企业通常已有现成的官方 `.docx` 模板。用 `word-dsl extract`（别名 `word-dsl scaffold`）一键提取其中的排版规范：

```bash
# 抽取完整可编译的 .wdsl 骨架
word-dsl extract school_template.docx -o template.wdsl

# 仅抽取 preamble 样式与预设，供主文档直接 `import`
word-dsl extract school_template.docx --template-only -o template.wdsl
```

自动抽取并规范化输出：

- 文档元数据与东亚排版 `settings`（标点压缩、`east_asia_layout`、默认制表位、语言）
- 页面尺寸、页边距、装订线与 `doc_grid` 文档网格 `preset`
- `word.styles.normal`、`heading1..9`、`toc1..9` 以及正文实际用到的自定义段落/字符样式
- 多分节结构、页码格式与首页/奇偶/默认页眉页脚

> [!TIP]
> 常用微调选项：`--all-styles`（保留未使用的自定义样式）、`--all-sections`（不合并相邻同版式节）、`--no-chinese-sizes`（统一输出 `pt` 数值字号）、`--stdout`、`--format json`。

---

## 核心特性一览

### 1. 中文学术排版与多文件工程化

把页面预设、文档网格、样式和章节容器抽离到模板文件，主文档只保留元信息与章节结构，正文文件零 `@p` 样板：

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

style body_cn: paragraph {
  based_on: word.styles.normal
  alignment: .justified
  indentation: { first_line_chars: 2.0 }
}

style quote_cn: paragraph {
  based_on: word.styles.normal
  indentation: { start_chars: 2.0, end_chars: 2.0 }
}

component chapter_section() -> blocks {
  @section(
    page: presets.thesis_page,
    doc_grid: presets.thesis_grid,
    break_type: .next_page,
    prose_style: styles.body_cn,
  ) {
    @header(.default) {
      @p(alignment: .center)[@word.style_ref(word.styles.heading1)]
    }
    @footer(.default) {
      @p(alignment: .center)[第 @word.page() 页 / 共 @word.pages() 页]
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

metadata { title: "学位论文", author: ["Ada"], language: "zh-CN" }
---

@document {
  @tpl.chapter_section { @include "chapters/ch1.wdsl" }
  @tpl.chapter_section { @include "chapters/ch2.wdsl" }
}
```

```wdsl
// chapters/ch1.wdsl（纯正文，自动套用 body_cn 样式）
# 第 1 章 绪论

本章介绍研究背景与主要工作。

@prose(tpl.styles.quote_cn) {
  需要局部切换段落样式时，直接嵌套样式作用域即可，无需拆分新节。
}
```

### 2. 原生 OMML 数学公式

内置纯 Rust LaTeX 解析器，直接编译为 Word 原生 `<m:oMath>` / `<m:oMathPara>`，覆盖分式、根式、巨算符、弹性括号、矩阵、`cases`、`aligned`、`\boxed` 与全套 STEM 符号：

```wdsl
// 行内公式（两种等价写法）
设色差为 $\Delta E = \sqrt{(\Delta L^*)^2 + (\Delta a^*)^2 + (\Delta b^*)^2}$，或写作 @math[\alpha + \beta = \gamma]。

// 居中展示公式
$$
\int_{-\infty}^{+\infty} e^{-x^2} \, dx = \sqrt{\pi}
$$

// 编号展示公式：按当前节版心宽度自动计算居中 + 右对齐制表位，并注册交叉引用书签
@math(number: .auto, label: "eq_dv", size: .小四) {
  D_v = \frac{1}{|M|} \sum_{i \in M} \left| V_{\mathrm{rep}}(i) - V_{\mathrm{ori}}(i) \right|
}

// 数据驱动动态公式（可在 @for / @if / @component 中使用）
@for eq in params.equations {
  @math(expr: eq)
}
```

> [!NOTE]
> 块级 `@math` 自动切换单倍自适应行距并清零首行缩进，即使正文 `Normal` 使用固定行距（如 `22pt`），高矩阵和分式也不会上下重叠。

### 3. 文献引用、图表自动编号与可复用三线表

内置 BibTeX（`.bib`）与 CSL-JSON（`.json`）解析器，支持 **GB/T 7714-2015**（双语 `等` / `et al.` 与 `[J]`/`[M]`/`[C]`/`[EB/OL]`）、**IEEE**、**APA**、**MLA**、**Chicago**；可配合 `@caption`、`@word.tof()` / `@word.tot()` 与声明式 `style : table` 完成整套学术排版：

```wdsl
---
bibliography {
  sources: ["refs.bib"]
  style: .gb_t_7714
  sort: .citation_order
  superscript: true
  compress: true
  links: true
  numbering: .native_list  // Word 原生编号列表 + 实时 REF \r \h 交叉引用（默认 .static）
}

settings {
  captions: {
    figure: { prefix: "图 ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    table: { prefix: "表 ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    equation: { prefix: "(", suffix: ")", chapter_level: 1, chapter_separator: "-" }
  }
}

style tbl_hdr: paragraph {
  font: { size: .五号, bold: true }
  alignment: .center
}

style tbl_cell: paragraph {
  font: { size: .五号 }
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

# 第一章 实验结果

相关研究@cite("ma2024", "yu2024", "pogorelov2017")表明，各方法对比如@word.ref("tbl_metrics")所示：

@caption(.table, label: "tbl_metrics")[评价指标对比]
@table(style: styles.three_line, columns: [40%, 30%, 30%]) {
  @thead {
    @cell[方法]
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

# 参考文献
@bibliography(style: .gb_t_7714)
```

> [!TIP]
> 开启 `numbering: .native_list` 后，参考文献以 Word 原生 `[%1]` 编号列表输出，正文引用自动生成原生 `REF \r \h` 域——即便交付后在 Word 中手动增删文献并按 `F9`，所有编号依然自动顺号。

### 4. Typst 风格代码块（`@code`）

克制、干净、适合屏幕阅读与论文打印的原生 Word 代码卡片，内置 `.light`（默认浅灰底 + 0.5pt 细边 + Typst 语法配色）、`.mono`（黑白打印友好）与 `.dark` 三套主题，也支持 `source: "path/to/file.rs"` 直接嵌入外部源码：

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

### 5. 强类型参数化文档与高级 Word 特性

支持 `params`（由 `--params data.json` 或 Rust `InputValues` 注入）、`enum`、`option<T>`、`let`、纯函数 `fn`、穷尽 `@match`、有限 `@for` 与列表推导；同时完整覆盖复杂中文版式与 Word 协作特性：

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
  .approved => { @p[状态：已审定] }
  .draft => { @p[状态：草稿] }
}

@for row in params.rows {
  @p[@row.name：@pct(row.score)%]
}

// 固定宽度分散对齐（<w:fitText>）与指定字体符号（<w:sym>）
@p[@span(fit_width: 48pt)[日期]：2026.06.14　@symbol(font: "Wingdings 2", char: "F052") 公开]

// 图片单边等比缩放、居中与图文不分离
@image(source: "arch.png", size: { width: 140mm }, alignment: .center, keep_with_next: true, alt: "架构图")

// 竖排书脊文本框
@textbox(
  width: 44pt, height: 670pt, x: 201pt, y: 6pt,
  text_direction: .vertical_rotated, vertical_alignment: .top,
  fill: #FFFFFF, border: { width: 0.75pt, color: #000000 },
) { @p[论文题目　作者　学校] }

// 脚注、批注、同段修订与内容控件（支持 data_store Custom XML 绑定）
@p[正文@footnote { @p[脚注说明] }，@comment(author: "审稿人")[待核对]{ @p[请补充单位] }，@del(author: "A")[旧值]@ins(author: "A")[新值]。]
```

完整语言与构造器参考见 [`docs/dsl-language-design.md`](docs/dsl-language-design.md)。

---

## 方案对比

| 维度 | `word-dsl` | 手工编辑 Word | Pandoc (`md -> docx`) | `python-docx` 脚本 |
|---|---|---|---|---|
| **Git 协作与确定性 Diff** | 纯文本源码 + 字节级确定性输出 | 二进制文件，难 diff / 易串行 | 纯文本，但复杂版式常需后处理 | 命令式代码，样式与内容耦合 |
| **中文 / 学术规范 1:1 控制** | 原生中文字号、`doc_grid`、`fitText`、分节页眉与 `STYLEREF` | 手工逐项点击，易飘移 | 依赖外部 `reference.docx` 与 Lua Filter | 需手写底层 XML 补齐高级特性 |
| **原生 OMML 数学公式** | 内置 LaTeX → OMML，编号与行距自动处理 | 手动插入公式与制表位 | 支持基础公式，编号需插件 | 需自行拼装 OMML XML |
| **现有 `.docx` 模板迁移** | `word-dsl extract` 一键抽取可编译骨架 | 直接在模板上改 | 作为参考样式引入 | 需手动拆包查 XML |
| **编译期静态检查 & IDE 体验** | 强类型检查 + 全功能 LSP + Tree-sitter | 无 | 有限 | 运行时报错 |

---

## CLI 与编辑器集成

### CLI 命令

```bash
word-dsl build <INPUT> [-o FILE] [--pdf[=FILE]] [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json] [--progress auto|always|never]
word-dsl extract <INPUT.docx> [-o FILE] [--template-only] [--all-styles] [--all-sections] [--no-chinese-sizes] [--stdout] [--format json]
word-dsl check <INPUT> [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json]
word-dsl fmt [--check | --stdout | --stdin] [FILES...]
word-dsl lsp
```

- 直接运行 `word-dsl <INPUT>` 等价于 `word-dsl build <INPUT>`；`word-dsl scaffold` 是 `word-dsl extract` 的别名。
- 终端下自动展示 Zig 风格分层编译进度树与终端原生 `OSC 9;4` 进度条，CI / 重定向场景自动降级为干净输出。
- `build` 与原地 `fmt` 均采用同目录临时文件原子替换；`--format json` 输出带版本 schema（`DIAGNOSTIC_JSON_SCHEMA_VERSION`）的跨文件诊断（含字节偏移、行列与 UTF-16 范围）。

### Neovim 官方插件 + Tree-sitter + LSP

仓库内置零外部依赖的官方 Neovim 插件 [`editors/nvim/`](editors/nvim/README.md) 与自研 Tree-sitter 语法 [`editors/tree-sitter-word-dsl/`](editors/tree-sitter-word-dsl/)：

- **一键安装 Tree-sitter 解析器**：仓库自带预生成的 C 解析器（无需 Node.js），在 Neovim 中执行 `:WordDslInstallParser` 或运行 `bash editors/tree-sitter-word-dsl/build.sh` 即可启用双模式语法高亮、折叠、缩进，以及 `$...$` / `@math` 内嵌 LaTeX、`@code(lang: "...")` 动态语言高亮。
- **全功能 `word-dsl lsp`**：
  - 跨文件实时诊断（编辑子章节时自动识别父入口与 `assets/` 根目录）
  - 上下文补全、悬停文档、签名提示（内置指令与自定义 `fn` / `component`）、跳转定义、查找引用、安全重命名（`prepareRename` / `rename`）、文档高亮
  - **Inlay Hints**：自动显示中文字号对应的 `pt` 换算（`.小四` → `: 12pt`）、交叉引用目标预览、BibTeX 引文作者年份预览
  - **颜色色块与拾色器**（`documentColor`）、**可点击路径链接**（`import` / `@include` / `bibliography` / `@image`）、代码折叠、语义着色与工作区符号搜索
- **缓冲区命令**：`:WordDslBuild`、`:WordDslPdf`、`:WordDslCheck`、`:WordDslFormat`、`:WordDslInstallParser`，与 Quickfix 无缝联动。

<details>
<summary>展开 <code>lazy.nvim</code> 一键接入配置</summary>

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

更多选项（本地开发路径、`conform.nvim` 集成、自定义 `asset_root`）见 [`editors/nvim/README.md`](editors/nvim/README.md)。

</details>

---

## 作为 Rust 库嵌入

```rust
use std::io::Cursor;
use std::path::Path;
use word_dsl::{
    Compiler, DiagnosticReport, ExtractOptions, Extractor, FileSystemAssetStore, Formatter,
    InputValue, InputValues,
};

fn build_report(source: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // 1. 可选：从已有 Word 模板逆向抽取 .wdsl 骨架
    let _scaffold = Extractor::new(ExtractOptions::default())
        .extract_path(Path::new("official_template.docx"))?;

    // 2. 可选：无损规范化源码
    let formatted = Formatter::new().format(source);

    // 3. 构造强类型输入并编译至任意 Write + Seek 目标
    let mut inputs = InputValues::new();
    inputs.insert("title", InputValue::String("季度报告".to_owned()));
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

同时提供多文件 `FileSystemModuleLoader` / `InMemoryModuleLoader`（`build_with_modules` / `check_with_modules`）与可嵌入的 `LspServer::stdio()` / `LspServer::run(...)`。

---

## 架构与文档

`word-dsl` 采用清晰的分层编译架构，在写盘前完成所有语法、类型、跨 story 引用、表格占用与 OOXML 结构检查：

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
<summary>展开查看源码目录映射</summary>

| 路径 | 职责 |
|---|---|
| `src/syntax/` | 双模式词法分析、无损 `rowan` CST 与语法抽象层 |
| `src/module.rs` & `src/bib/` | 静态多文件模块加载、循环依赖检测、BibTeX / CSL-JSON 解析与文献格式化 |
| `src/math/` | 纯 Rust LaTeX 数学解析器、语义数学 IR 与 STEM 符号表 |
| `src/code_highlight.rs` | Typst 风格多语言词法高亮与主题配色（`.light` / `.mono` / `.dark`） |
| `src/frontend/` & `src/core/` | 参数类型系统、表达式求值、组件展开、表格样式与学术交叉引用解析 |
| `src/hir/` & `src/mir/` | 文档 story/catalog、Word 语义正规化、单位换算与表格占用校验 |
| `src/lower/` & `src/lir/` & `src/emit/` | Schema-ready OOXML / OMML 降级与字节级确定性 ZIP / XML 发射器 |
| `src/extract/` | 现有 `.docx` 模板逆向解析与 `.wdsl` 骨架生成器 |
| `src/format/` & `src/lsp/` | 无损幂等 CST 格式化器与跨文件 stdio LSP 服务端 |
| `editors/tree-sitter-word-dsl/` & `editors/nvim/` | Tree-sitter 语法、多语言注入查询与官方 Neovim 插件 |

</details>

### 深入阅读

- [`docs/dsl-language-design.md`](docs/dsl-language-design.md) — 完整语言语法、构造器与诊断规范
- [`docs/dsl-ir-architecture.md`](docs/dsl-ir-architecture.md) — Surface / Core / HIR / MIR / LIR 分层设计
- [`docs/ir-model-design.md`](docs/ir-model-design.md) — IR、catalog、story、域与包模型
- [`docs/word-ooxml-research.md`](docs/word-ooxml-research.md) — Word / OOXML 能力矩阵与标准参考
- [`docs/rust-coding-guidelines.md`](docs/rust-coding-guidelines.md) — 仓库 Rust 编码规范
- [`CHANGELOG.md`](CHANGELOG.md) — 版本演进记录

---

## 参与贡献

欢迎通过 [Issues](https://github.com/RigelNana/word_dsl/issues) 反馈问题、提交真实 Word 模板适配需求，或直接发起 Pull Request。提交前请运行本地检查：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

集成测试内置 `ooxmlsdk` 对生成的 `.docx` 执行完整 OOXML Schema 校验，覆盖字节确定性、`extract` 往返编译、CST 格式化幂等性与 LSP 协议交互。

<p align="right"><a href="#readme-top">⬆ 回到顶部</a></p>
