# word-dsl

**用强类型 DSL 编写、经多层 IR 编译为确定性 `.docx` 的 Rust Word 文档编译器。**

> 当前状态：开发预览版（`0.1.0`，`publish = false`）。支持从源码直接生成学术论文、技术报告、合同草案与参数化业务表单；不是现有 DOCX 编辑器，也不提供无损 round-trip 导入。

```mermaid
flowchart LR
  A["*.wdsl 源码"] --> D["word-dsl 编译器"]
  B["params.json（可选）"] --> D
  C["PNG / JPEG 资源"] --> D
  D --> E["确定性 .docx"]
```

---

## 为什么是 `word-dsl`

直接拼 OOXML 模板容易踩到元素顺序违规、失效 relationship、跨 story 引用错误或重叠单元格；用脚本命令式拼装又难以维护样式与结构。`word-dsl` 用完整编译管线把这些问题前移到编译期：

```text
Surface / Lossless CST
  → Typed Frontend（参数、类型、纯函数、组件、有限展开）
  → Core（语义文档） → HIR（story/catalog） → MIR（Word 正规化与布局）
  → LIR（schema-ready OOXML 模型） → Emitter（确定性 ZIP / XML）
```

- **写意图，不写 XML 标签**：顶部可选 `--- ... ---` Code preamble 声明样式、主题、参数与组件；正文像 Markdown 一样自然书写，用 `@` 统一触发强类型构造器。
- **原生 Word 能力，不做降级截图**：公式编译为 Word/WPS 可直接双击编辑的原生 **OMML**（`<m:oMath>` / `<m:oMathPara>`）；支持中文字号、文档网格、行单位段距、自适应分散对齐（`<w:fitText>`）、竖排文本框、多级标题自动编号与 `STYLEREF` 动态页眉。
- **编译前拦截错误**：语法、类型、值域、书签引用、story 边界与表格占用在写盘前全部校验；有错绝不写出半个 DOCX。
- **字节级确定性**：相同输入在相同版本与 target 下输出完全相同的 `.docx` 字节（固定 ZIP 条目顺序、时间戳、ID 与 XML 属性顺序），便于 Git 审计与 CI 回归测试。

---

## 能力全景

| 领域 | 已实现能力 |
|---|---|
| **正文与行内** | UTF-8 裸 Markdown prose（支持 `settings.prose_style`、`@section(prose_style:)` 与局部 `@prose(...) { ... }` 三级默认段落样式作用域，且自动隔离页眉/页脚/表格/列表/文本框/脚注/批注）、`@p`、1–9 级标题、1–9 级多级/自定义编号列表（含 `apply_to_headings` 标题自动编号、续编、`@item` 多块内容）、粗体/斜体/下划线/上下标/删除线、typed `@span`（含 `fit_width` `<w:fitText>`）、`@symbol(font:, char:)`（`<w:sym>`）、`@br`/`@tab`/`@page_break`/`@column_break`、外部与内部书签 `@link` |
| **原生数学公式（OMML）** | 行内 `$...$` / `@math[...]`、块级 `$$...$$` / `@math { ... }`、数据驱动 `@math(expr: ...)`；编号公式 `@math(number:, label:)` 按所在节版心宽度自动生成居中+右对齐制表位并注册可交叉引用书签；`settings.math`（`<m:mathPr>`）；纯 Rust LaTeX 解析器覆盖分式、根式、上下标、巨算符、弹性括号、极限、上下修饰、矩阵、分段 `cases`、对齐 `aligned`、`\boxed`、数学字体变体与全套 STEM 符号；完整保护 `$50–$100` 货币文本与 `\$` 转义 |
| **东亚与学术排版** | `settings`（东亚标点压缩、标点字距、`east_asia_layout` / `useFELayout`、默认制表位、`docDefaults` 语言）；`doc_grid` 文档网格；`before_lines`/`after_lines` 行单位段距；有符号左右缩进与 `0pt` 显式清零；完整中文字号（`.初号`–`.八号`）；内建 `word.styles.normal` / `heading1..9` / `toc1..9` 定制 |
| **页面与分节** | A3/A4/A5/Letter/Legal/Tabloid/自定义纸张、横竖向、页边距、装订线、镜像页边距；多 `@section`、分节类型（`.next_page` / `.continuous` / `.even_page` / `.odd_page`）、节级页码格式与起始值、`different_first_page`、等宽分栏与分隔线、行号、默认/首页/奇偶页页眉页脚及空 `@header {}`/`@footer {}` 清空继承 |
| **表格与图形** | `.fixed`/`.autofit` 表格、绝对/百分比/`.auto` 列宽、`@thead` 重复表头、跨行跨列、多块单元格、动态 `@for`/`@if` 行列、全套几何边框与底纹；块级/行内 PNG/JPEG（支持单边按原图比例缩放、`alignment`、`keep_with_next`）；支持锚定/环绕/竖排 `text_direction`/垂直对齐/填充/边框/z-order 的浮动 `@textbox` |
| **多文件模块化** | `import "templates/foo.wdsl" as foo` 复用样式、页面/网格 `preset`、编号、数据存储、枚举、常量、函数与组件；`@include "chapters/ch1.wdsl"` 按章节拆正文（支持纯正文继承父级作用域与独立带 preamble 章节）；`blocks` 组件支持输出 `@section` 及 `{ ... }` + `@children` 插槽；`metadata`/`settings`/`theme`/`word.styles.*` 单例自动继承、本地覆盖与兄弟冲突检测（`WD2007`） |
| **数据与模板** | 强类型 `params`（JSON / Rust `InputValues` 注入）、`enum`、`option<T>`、record、list、`let`、纯函数 `fn`、`blocks`/`inline` `component`、typed `@if`/`@else`、穷尽 `@match`、有限 `@for`、list comprehension、闭区间 |
| **文献与自动编号** | 加载 `.bib`（BibTeX，含 `@string` 宏/LaTeX 重音解码/中英文作者解析）与 CSL-JSON（`.json`）；行内 `@cite(...)` 自动顺序编号、连续压缩 `[1-3]`、上标/行内/叙述模式与点击跳转文献；`@bibliography(...)` 一键生成 GB/T 7714-2015（双语 `等`/`et al.` 与 `[J]`/`[M]`/`[C]`/`[EB/OL]`）、IEEE、APA、MLA、Chicago 悬挂缩进文献表，支持默认静态超链（`numbering: .static`）与 Word 原生编号列表 + 实时 `REF \r \h` 交叉引用模式（`numbering: .native_list`，在 Word 中直接增删条目按 `F9` 仍自动顺号）；`@word.ref(..., mode: .text\|.number\|.number_no_context\|.number_full, suppress_non_delimiters:)` 支持原生段落编号交叉引用；`@caption`、`@math(number: .auto)`、`settings.captions`、`@word.seq(...)` 与 `@word.tof()`/`@word.tot()`/`@word.list_of(...)` 输出原生 `SEQ` / `STYLEREF \s` / `TOC \c` 域 |
| **Word 域与协作** | `@word.page()`、`@word.pages()`、`@word.toc(...)`、`@word.tof()`/`@word.tot()`/`@word.list_of(...)`、`@word.seq(...)`、`@word.ref(...)`、`@word.page_ref(...)`、`@word.style_ref(...)`；`@bookmark`、`@footnote`、`@endnote`、`@comment`、同段 `@ins`/`@del` 修订 |
| **表单与 Custom XML** | 行内/块级/行级/单元格级内容控件（`@sdt.<kind>` 与 `sdt: { ... }`），支持 rich/plain text、combo box、dropdown、date、checkbox、picture、group、repeating section 等及 `data_store` Custom XML 数据绑定 |
| **工具链与 DX** | 原子落盘 CLI（`build`/`check`/`fmt`/`extract`/`lsp`，支持 `--module-root` 与 `--pdf`）、**现有 `.docx` 模板逆向抽骨架**（`word-dsl extract` / `scaffold`，自动抽取 `settings`、页面/网格预设、`Normal`/`Heading1..9`/`TOC1..9`、常用段落/字符样式、分节与页眉页脚）、无损幂等 CST 格式化器、机器可读 JSON 诊断（含跨文件来源与 UTF-16 范围）、跨文件 stdio LSP、内置 Tree-sitter 语法与零依赖官方 Neovim 插件 |

---

## 快速开始

### 1. 构建与安装

需要 Rust stable toolchain：

```bash
git clone https://github.com/RigelNana/word_dsl.git
cd word_dsl
cargo install --path .
word-dsl --version
```

### 2. 编写第一个文档

创建 `hello.wdsl`：

```text
---
metadata {
  title: "Hello word-dsl"
  author: ["Ada"]
  language: "zh-CN"
}
---

# Hello word-dsl

这是一个由 **Rust** 编译生成的 Word 文档，原生支持行内数学公式 $E = mc^2$ 与块级编号公式：

@math(number: "(1)", label: "eq_euler") {
  e^{i\pi} + 1 = 0
}

- 接近 Markdown 的正文书写体验
- `@` 统一的强类型文档构造器
- 确定性、通过 OOXML schema 校验的 `.docx` 输出

@p(alignment: .center)[引用 @link(bookmark: "eq_euler")[式 (1)]，且普通价格 $50 到 $100 保持原样。]
```

### 3. 编译、校验与格式化

```bash
# 编译为 hello.docx（等价于 `word-dsl hello.wdsl -o hello.docx`）
word-dsl build hello.wdsl -o hello.docx

# 仅走完整编译管线校验，不写文件（支持 --format json）
word-dsl check hello.wdsl

# 无损格式化源码（幂等，且保证编译产物字节不变）
word-dsl fmt hello.wdsl

# 从现有 Word 模板逆向抽取可编译的 .wdsl 骨架（别名：word-dsl scaffold）
word-dsl extract school_template.docx -o template.wdsl

# 仅抽取 preamble 模板模块（适合 import "template.wdsl" as tpl 复用）
word-dsl extract school_template.docx --template-only -o template.wdsl
```

---

## 真实场景示例：参数化技术报告 / 学术片段

下面在一个文件中组合强类型参数、`enum`、纯函数、中文排版设置、三线表、原生 OMML 编号公式与循环展开：

```text
---
enum Status { draft, approved }

params {
  title: string,
  status: Status = .approved,
  metrics: list<{ name: string, iou: decimal, dice: decimal }>
}

settings {
  east_asia_layout: true
  default_tab_stop: 21pt
  math: { font: "Cambria Math", nary_limits: .under_over }
}

style word.styles.normal: paragraph {
  font: {
    family: { ascii: "Times New Roman", east_asia: "宋体" },
    size: .小四,
  }
  spacing: { line: { exact: 22pt } }
}

style body_cn: paragraph {
  based_on: word.styles.normal
  alignment: .justified
  indentation: { first_line_chars: 2.0 }
}

fn format_pct(v: decimal) -> decimal = v * 100
---

@document {
  @section(
    page: { size: .a4, margin: { top: 28mm, right: 25mm, bottom: 28mm, left: 25mm } },
    doc_grid: { type: .lines, line_pitch: 20.1pt, char_space: 4096 },
  ) {
    @header(.default) {
      @p(alignment: .center)[@word.style_ref(word.styles.heading1)]
    }
    @footer(.default) {
      @p(alignment: .center)[第 @word.page() 页 / 共 @word.pages() 页]
    }

    # @params.title

    @match params.status {
      .approved => {
        @p(style: styles.body_cn)[本文档已通过审核。给定输入图像 $I \in \mathbb{R}^{H \times W \times 3}$ 与掩码 $M \in \{0, 1\}^{H \times W}$，交并比定义如 @link(bookmark: "eq_iou")[式 (1)] 所示：]
      }
      .draft => {
        @p(style: styles.body_cn)[当前为草稿版本。]
      }
    }

    @math(number: "(1)", label: "eq_iou", spacing: { before: 4pt, after: 4pt }) {
      \mathrm{IoU} = \frac{|P \cap G|}{|P \cup G|}
    }

    @table(
      layout: .fixed,
      width: 100%,
      columns: [40%, 30%, 30%],
      borders: {
        top: { style: .single, size: 1.5pt, color: #000000 },
        bottom: { style: .single, size: 1.5pt, color: #000000 },
        left: { style: .none },
        right: { style: .none },
        inside_horizontal: { style: .none },
        inside_vertical: { style: .none },
      },
    ) {
      @thead(allow_split: false) {
        @cell(borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } })[方法]
        @cell(borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } })[IoU (%)]
        @cell(borders: { bottom: { style: .single, size: 0.75pt, color: #000000 } })[Dice (%)]
      }
      @for row in params.metrics {
        @row {
          @cell[@row.name]
          @cell[@format_pct(row.iou)]
          @cell[@format_pct(row.dice)]
        }
      }
    }
  }
}
```

配套 `params.json`：

```json
{
  "title": "第 4 章 实验结果分析",
  "status": "approved",
  "metrics": [
    { "name": "HSV 阈值法", "iou": 0.65, "dice": 0.79 },
    { "name": "HFA-Net", "iou": 0.72, "dice": 0.84 },
    { "name": "HFA-HSV 融合", "iou": 0.75, "dice": 0.86 }
  ]
}
```

```bash
word-dsl build report.wdsl --params params.json -o report.docx
```

---

## 核心语法速览

### 1. 双模式文件结构

- **顶部可选 `--- ... ---` Code preamble**：存放全部声明（`import`、`bibliography`、`metadata`、`settings`、`theme`、`style`、`preset`、`numbering`、`data_store`、`enum`、`params`、`let`、`fn`、`component`），无 `@` 前缀。
- **Markup 正文**：直接写段落、标题（`#`）与列表（`-` / `1.`）；所有指令与插值均以 `@` 触发（邮箱如 `alice@example.com` 自动保持字面文本）。
- **统一约定**：所有枚举选项采用 `.variant` 点前缀（`.a4`、`.center`、`.小四`），所有嵌套结构采用 `{ key: value }`，`(` `)` 仅用于参数列表与表达式分组。

### 2. 原生数学公式

```text
// 行内公式（两种等价写法）
设误差为 $\Delta E = \sqrt{(\Delta L^*)^2 + (\Delta a^*)^2 + (\Delta b^*)^2}$，或写作 @math[\alpha + \beta = \gamma]。

// 无编号居中展示公式
$$
\int_{-\infty}^{+\infty} e^{-x^2} \, dx = \sqrt{\pi}
$$

// 编号展示公式：自动按节版心宽度计算居中+右对齐制表位，并注册书签供 @word.ref / @link 引用
@math(number: "(4-2)", label: "eq_dv", size: .小四) {
  D_v = \frac{1}{|M|} \sum_{i \in M} \left| V_{\mathrm{rep}}(i) - V_{\mathrm{ori}}(i) \right|
}

// 数据驱动动态公式（可在 @for / @if / @component 中使用）
@for eq in params.equations {
  @math(expr: eq)
}
```

> 块级 `@math` 默认使用单倍自适应行距并清零首行缩进，即使正文 `Normal` 样式使用固定行距（如 `22pt`）也不会导致矩阵、`cases`、`aligned` 或 `\underbrace` 上下重叠。

### 3. 多文件模块与章节拆分

将样式、页面/网格预设和版式组件抽离到模板文件，主文档仅保留元信息与章节结构：

```text
// templates/thesis.wdsl
---
preset thesis_page: page {
  size: .a4
  margin: { top: 28mm, right: 25mm, bottom: 28mm, left: 25mm }
}

preset thesis_grid: doc_grid {
  type: .lines
  line_pitch: 20.1pt
  char_space: 4096
}

style body_cn: paragraph {
  alignment: .justified
  indentation: { first_line_chars: 2.0 }
}

component chapter_section() -> blocks {
  @section(
    page: presets.thesis_page,
    break_type: .next_page,
    doc_grid: presets.thesis_grid,
    prose_style: styles.body_cn,
  ) {
    @children
  }
}
---
```

```text
// main.wdsl
---
import "templates/thesis.wdsl" as tpl

metadata { title: "毕业论文", author: ["张三"], language: "zh-CN" }
---

@document {
  @tpl.chapter_section { @include "chapters/ch1.wdsl" }
  @tpl.chapter_section { @include "chapters/ch2.wdsl" }
}
```

```text
// chapters/ch1.wdsl（纯正文，零 @p 样板，自动套用 body_cn 样式）
# 第 1 章 绪论

本章介绍研究背景与主要工作。

@prose(tpl.styles.quote_cn) {
  需要局部切换段落样式时，直接用 `@prose(...) { ... }` 包裹即可，无需分节。
}
```

### 4. BibTeX / CSL-JSON 文献引用与图表/公式自动编号

```text
---
bibliography {
  sources: ["refs.bib", "extra.json"]
  style: .gb_t_7714
  sort: .citation_order
  superscript: true
  compress: true
  links: true
  numbering: .native_list  // 可选：Word 原生 `[%1]` 编号列表 + `REF \r \h` 交叉引用（默认 `.static`）
}

settings {
  captions: {
    figure: { prefix: "图 ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    table: { prefix: "表 ", chapter_level: 1, chapter_separator: ".", separator: "  " }
    equation: { prefix: "(", suffix: ")", chapter_level: 1, chapter_separator: "-" }
  }
}
---

@word.tof()
@word.tot()

# 第一章 绪论

相关研究@cite("ma2024", "yu2024", "pogorelov2017")表明，见@word.ref("fig_arch")与公式@word.ref("eq_loss")。

@caption(.figure, label: "fig_arch")[系统总体架构图]
@caption(.table, label: "tbl_metrics")[评价指标对比]

@math(number: .auto, label: "eq_loss") {
  \mathcal{L} = \lambda_1 \mathcal{L}_1 + \lambda_2 \mathcal{L}_2
}

# 参考文献
@bibliography(style: .gb_t_7714)
```

> `@cite(...)` 自动编号、合并连续引用（`[1-3]`）并生成可点击内部跳转；开启 `numbering: .native_list` 时，文末参考文献以 Word 原生 `[%1]` 编号列表输出，正文引用自动转为原生 `REF \r \h`（范围引用起止号采用 `REF \r \t \h`），即使脱离编译器在 Word 里手动增删文献条目并按 `F9` 仍会自动顺号。普通列表项也可用 `@word.ref("item", mode: .number)` 生成原生段落编号交叉引用。`@caption` 与 `@math(number: .auto)` 输出原生 Word `SEQ` 域（配合章节标题编号时联动 `STYLEREF 1 \s`）及确定的初始显示值。

### 5. 东亚排版、图形与协作

```text
// 固定宽度分散对齐（<w:fitText>）与指定字体符号（<w:sym>）
@p[@span(fit_width: 48pt)[日期]：2026.06.14　@symbol(font: "Wingdings 2", char: "F052") 公开]

// 图片单边等比缩放 + 居中 + 图文不分离
@image(source: "fig1.png", size: { width: 140mm }, alignment: .center, keep_with_next: true, alt: "架构图")

// 竖排书脊文本框
@textbox(
  width: 44pt, height: 670pt, x: 201pt, y: 6pt,
  text_direction: .vertical_rotated, vertical_alignment: .top,
  fill: #FFFFFF, border: { width: 0.75pt, color: #000000 },
) { @p[论文题目　作者　学校] }

// 脚注、批注、修订与内容控件
@p[正文@footnote { @p[脚注说明] }，@comment(author: "审稿人")[待核对]{ @p[请补充单位] }，@del(author: "A")[旧值]@ins(author: "A")[新值]。]
```

完整语言与构造器规范请查阅 [`docs/dsl-language-design.md`](docs/dsl-language-design.md)。

---

## CLI 与编辑器集成

### CLI 命令

```bash
word-dsl build <INPUT> [-o FILE] [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json] [--color auto|always|never]
word-dsl check <INPUT> [--params FILE] [--asset-root DIR] [--module-root DIR] [--format human|json]
word-dsl fmt [--check | --stdout | --stdin] [FILES...]
word-dsl lsp
```

- 直接运行 `word-dsl <INPUT>` 等价于 `word-dsl build <INPUT>`（向后兼容）。
- `--module-root DIR` 指定 `import` / `@include` 路径沙箱根目录（默认取入口 `<INPUT>` 所在目录）。
- `build` 与原地 `fmt` 均采用同目录临时文件 + 原子替换，失败时不会破坏已有文件。
- `--format json` 输出带版本 schema（`DIAGNOSTIC_JSON_SCHEMA_VERSION`）的机器可读诊断，同时提供跨文件源码归属、字节偏移、1-based 行列与 0-based UTF-16 范围。

### Neovim 官方插件

仓库内置零外部依赖的 Neovim 插件 [`editors/nvim/`](editors/nvim/README.md)，开箱提供：

- `*.wdsl` 文件类型识别与双模式语法高亮
- 原生 Neovim 0.11+ `vim.lsp.config` / `word-dsl lsp` 接入（实时诊断、格式化、上下文补全、符号大纲、悬停提示、跳转定义）
- `:WordDslBuild`、`:WordDslCheck`、`:WordDslFormat` 缓冲区命令与 Quickfix 联动

完整 `lazy.nvim` 与 `conform.nvim` 配置见 [`editors/nvim/README.md`](editors/nvim/README.md)。

---

## Rust 库 API

```rust
use std::io::Cursor;
use word_dsl::{
    Compiler, DiagnosticReport, FileSystemAssetStore, Formatter, InputValue, InputValues,
};

fn compile_example(source: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // 1. 可选：无损格式化
    let formatted = Formatter::new().format(source);

    // 2. 构造不可变强类型输入与资源根目录
    let mut inputs = InputValues::new();
    inputs.insert("title", InputValue::String("季度报告".to_owned()));
    let assets = FileSystemAssetStore::new("./assets")?;

    // 3. 编译至任意 Write + Seek 目标
    let compiler = Compiler::new();
    match compiler.build_with_inputs(&formatted, &inputs, &assets, Cursor::new(Vec::new())) {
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

- 多文件编译：通过 `FileSystemModuleLoader` / `InMemoryModuleLoader` 配合 `Compiler::build_with_modules`、`check_with_modules`、`check_for_editor_with_modules` 启用跨文件模块加载。
- 仅校验：`Compiler::check` / `check_with_assets` / `check_with_inputs` / `check_for_editor`（编辑器模式会为缺失的必填 `params` 生成确定性占位值以持续提供诊断）。
- 嵌入 LSP：`LspServer::stdio()` 或 `LspServer::run(connection)`。

---

## 工程保证与边界

### 核心保证

- **确定性**：固定 ZIP 条目顺序、压缩方式、时间戳、relationship/bookmark/drawing/SDT ID 与 XML 属性顺序；`fmt` 前后编译输出字节完全一致。
- **失败不落盘**：任一阶段产生诊断即中止编译，不写出残缺 `.docx`。
- **按需生成**：`styles.xml`、`numbering.xml`、`settings.xml`、`comments.xml`、`footnotes.xml`、`xmlns:m`、`<m:mathPr>` 等仅在文档实际使用对应特性时才生成。
- **安全边界**：`#![forbid(unsafe_code)]`；编译器绝不访问网络；`FileSystemAssetStore` 与 `FileSystemModuleLoader` 均拒绝绝对路径、`..` 路径穿越与符号链接逃逸；外部超链接仅放行 `http://`、`https://`、`mailto:`、`tel:`。

### 当前限制

- **面向生成而非编辑**：仅输出 OOXML Transitional `.docx`；不支持导入、修改或合并现有 `.docx`；不支持 `.docm`/VBA/ActiveX/加密/数字签名。
- **尚未覆盖的 Word 特性**：图表（Chart）、SmartArt、普通矢量图形组合、浮动图片、SVG、LaTeX 自定义宏（`\newcommand`）、邮件合并与 Word 365 线程化批注。
- **无内建分页引擎**：编译器不模拟 Word/WPS/LibreOffice 排版分页，不伪造页码/目录/普通 `@bookmark` `REF` 域的 cached result（相关域标记为 dirty 并启用 `w:updateFields`，由打开软件自动或按 `F9` 刷新；题注/自动公式的逻辑序号由编译器确定性预填缓存值）。
- **模块边界**：支持基于本地文件 DAG 的静态 `import` / `@include`；不支持远程 URL 导入、动态拼接路径导入或循环依赖。

---

## 架构与文档导航

| 路径 | 职责 |
|---|---|
| `src/module.rs` | 多文件 `ModuleLoader` 抽象、安全沙箱路径解析、静态依赖 DAG、`.bib`/`.json` 加载与循环依赖检测 |
| `src/bib/` | 零依赖 BibTeX & CSL-JSON 解析器、GB/T 7714 / IEEE / APA / MLA / Chicago 格式化与引用压缩 |
| `src/syntax/` | mode-aware lexer、lossless `rowan` CST、typed syntax facade |
| `src/math/` | 格式无关语义数学 IR（`MathExpr`）、纯 Rust LaTeX 数学解析器与 STEM 符号表 |
| `src/frontend/` | 参数 schema、callable catalog、typed 表达式求值与有限展开 |
| `src/core/` | 消除模板运行时后的强类型文档语义与 source provenance |
| `src/hir/` | 文档意图、typed catalog、story/flow 结构 |
| `src/mir/` | Word 语义正规化、表格占用校验、单位与布局计算 |
| `src/lower/` & `src/lir/` | MIR → schema-ready OOXML part / relationship / paragraph / OMML 模型 |
| `src/emit/` | `quick-xml` + `zip` 的 schema 顺序确定性序列化 |
| `src/compiler/` & `src/diagnostic/` | 公开编译/校验入口、稳定错误码与 JSON 诊断报告 |
| `src/format/` & `src/lsp/` | 无损 CST 格式化器与 stdio LSP 服务端 |
| `editors/nvim/` | 官方零依赖 Neovim 插件 |

### 深入阅读

- [`docs/dsl-language-design.md`](docs/dsl-language-design.md) — 完整语言语法、语义、终止模型与诊断设计
- [`docs/dsl-ir-architecture.md`](docs/dsl-ir-architecture.md) — Surface/Core/HIR/MIR/LIR 分层与跨层不变量
- [`docs/ir-model-design.md`](docs/ir-model-design.md) — 各层 IR、catalog、story、range、field 与 package 模型
- [`docs/word-ooxml-research.md`](docs/word-ooxml-research.md) — Word/OOXML 能力矩阵与标准参考
- [`docs/rust-coding-guidelines.md`](docs/rust-coding-guidelines.md) — 仓库 Rust 编码规范
- [`CHANGELOG.md`](CHANGELOG.md) — 完整版本演进记录

### 本地开发与验证

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo check --workspace --all-targets --all-features
```

集成测试通过 `ooxmlsdk` 对生成的 `.docx` 执行完整 OOXML schema 校验，并覆盖字节确定性、无错不写盘、CLI 事务替换、CST 格式化幂等性与 LSP 协议交互。
