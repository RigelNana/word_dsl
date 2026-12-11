# word-dsl

`word-dsl` 是一个用 Rust 实现的高层 Word 文档编译器：用面向作者的 DSL 描述内容、数据、样式和版式，经多层类型化 IR 编译为确定性的 Office Open XML Transitional `.docx` 文件。

> **当前状态：开发预览版（`0.1.0`）。** 已能端到端生成结构化报告、合同草案和业务表单；crate 尚未发布，能力边界仍在扩展。它是从源码生成新文档的编译器，不是现有 DOCX 编辑器，也不是完整 Word/OOXML SDK。

```mermaid
flowchart LR
  A[report.wdsl] --> D[word-dsl]
  B[params.json] --> D
  C[PNG / JPEG] --> D
  D --> E[确定性 DOCX]
```

## 一眼看懂

- **写什么**：顶部可选 `--- ... ---` Code preamble 放声明，正文是接近 Markdown 的 Markup，用 `@` 统一触发 `@section`、`@table`、`@image`、`@sdt.<kind>`、控制流与插值。
- **传什么数据**：用 `params` 声明输入 schema，运行时从 JSON 或 Rust `InputValues` 注入不可变数据。
- **能做什么**：页面与分栏、页眉页脚、样式、表格与合并单元格、图片、文本框、目录与引用、脚注尾注、批注、修订、内容控件、Custom XML。
- **怎样保证正确**：语法、类型、值域、引用、story 边界和表格占用在写 ZIP 前检查；非法源码不会写出半个 DOCX。
- **怎样保证可复现**：相同输入在相同 crate 版本和 target 下产生相同字节，包括固定的 ZIP 顺序、时间戳、relationship ID 和 XML 顺序。
- **怎样接入**：既有 CLI，也有 Rust 库 API；资源通过 `AssetStore` 注入，编译器不会自行访问网络。

快速入口：

- [5 分钟生成第一个 DOCX](#5-分钟生成第一个-docx)
- [能力地图](#能力地图)
- [从数据生成重复内容](#参数表达式与有限展开)
- [文档构造器](#文档构造器)
- [格式与样式](#格式与样式)
- [Word 动态能力与协作标记](#word-动态能力与协作标记)
- [Rust 库 API](#rust-库-api)
- [当前限制](#当前限制)

## 为什么不是 XML 模板

直接拼 OOXML 很容易产生 schema 顺序错误、失效 relationship、跨 story 引用、非法单位或互相重叠的表格单元格。`word-dsl` 把这些问题放到编译阶段解决：

```text
Surface / CST
  → typed Frontend plan
  → Core document semantics
  → story-aware HIR
  → Word-normalized MIR
  → schema-ready LIR
  → OOXML package
```

项目坚持四个边界：

1. **作者写意图，不写标签。** 不暴露 raw QName、relationship ID、part URI 或任意 field instruction。
2. **输入必须有类型。** 参数、enum、option、函数、组件和控制流在进入文档 IR 前完成检查与有限展开。
3. **Emitter 不猜。** Word 特有正规化在 MIR 完成，LIR 已满足输出顺序与值域。
4. **不静默降级。** 不支持的能力报错；不会悄悄丢属性或生成看似成功的 fallback markup。

## 能力地图

| 范围 | 当前已实现 |
|---|---|
| 正文 | UTF-8 prose、显式 `@p`、1–9 级 heading（支持 `apply_to_headings` 自动编号）、1–9 级多级/自定义编号列表、续编与块级 `@item { ... }` |
| 行内内容 | 粗体、斜体、下划线、上/下标、删除线、typed `@span`（含 `fit_width` 自适应分散对齐 `<w:fitText>`）、`@symbol(font:, char:)`（`<w:sym>` 符号字形）、`@br`/`@tab`/`@page_break`/`@column_break`、外部/书签 `@link`、值/inline-component `@` 插值 |
| 数据与模板 | `params`、JSON/Rust 输入、`enum`、`option`、record、list、`let`、纯函数、block/inline `component` |
| 控制流 | typed `@if`/`@else`、穷尽 `@match`、有限 `@for`、list comprehension、闭区间 |
| 页面 | A3/A4/A5/Letter/Legal/Tabloid/自定义纸张、横竖向、页边距、装订线、镜像页边距 |
| 节 | 多 `@section`、分节类型（`break_type: .next_page\|.continuous\|.even_page\|.odd_page`）、节级页码格式与起始值（`page_numbering`）、文档网格（`doc_grid: { type:, line_pitch:, char_space: }`）、等宽分栏、分隔线、节级行号、页眉页脚继承与空 `@header {}`/`@footer {}` 显式清空、默认/首页/奇偶页 slot |
| 表格 | `.fixed`/`.autofit`、绝对/百分比/`.auto` 列宽、`@thead`/`@row`/`@cell` 动态行、重复表头、跨行跨列、rich cell、typed table/row/cell 格式 |
| 图形 | 块级/行内 PNG/JPEG（支持单边按比例缩放、`alignment`、`keep_with_next`）；带锚定、环绕、定位、竖排 `text_direction`、垂直对齐 `vertical_alignment`、填充 `fill`、边框 `border`、锁和 z-order 的浮动文本框 |
| 样式 | `metadata`、`settings`（东亚标点压缩、标点字距、东亚排版兼容模式 `useFELayout`/compat 15、默认制表位、`docDefaults` 语言）、`theme` 主色/字体、自定义 paragraph/character `style`、内建 `word.styles.normal`/`heading1`..`heading9` 定制、字符/段落直接格式（含 `0pt` 显式清零与行单位 `before_lines`/`after_lines` 段距）、边框、底纹、tabs |
| Word 域 | `@word.page()`、`@word.pages()`、`@word.toc(...)`、`@word.ref(...)`、`@word.page_ref(...)`、`@word.style_ref(...)`；dirty field 与 `w:updateFields` |
| 引用与协作 | `@bookmark`、交叉引用、`@footnote`、`@endnote`、`@comment`、main-story 同段 `@ins`/`@del` 修订 |
| 表单 | inline/block/row/cell SDT（`@sdt.<kind>` 与 `sdt: { ... }`）、常见 Word 2007/2010/2012 内容控件、Custom XML data binding |
| 工具链与 DX | 无损 CST 格式化器（`word-dsl fmt`）、`word-dsl check`、JSON 诊断（`--format json`）、stdio LSP（`word-dsl lsp`：实时诊断、格式化、补全、符号大纲、悬停提示、跳转定义） |
| 工程属性 | lossless CST、UTF-8 byte span 与 UTF-16 映射、invalid-source no-write、按需 parts、确定性 ZIP/XML |

适合：批量报告、报价单、合同草稿、参数化模板、受控业务表单、可审计的 DOCX 构建流水线。

暂不适合：编辑或保真 round-trip 现有 DOCX、复杂出版级分页、任意 Word 功能自动化、宏/ActiveX、图表/SmartArt/公式、完整 Word 365 协作模型。完整边界见[当前限制](#当前限制)。

## 5 分钟生成第一个 DOCX

### 1. 构建 CLI

需要 Rust stable toolchain 与 Cargo。仓库当前 `publish = false`，请从源码构建：

```bash
git clone https://github.com/RigelNana/word_dsl.git
cd word_dsl
cargo build
```

查看命令：

```bash
cargo run -- --help
```

### 2. 写一个文档

创建 `hello.wdsl`：

```text
---
metadata {
  title: "Hello Word DSL"
  author: ["Ada"]
  language: "zh-CN"
}
---

# Hello Word DSL

这是一个由 **Rust** 编译生成的 Word 文档。

- 接近 Markdown 的正文
- `@` 统一的强类型文档构造器
- 确定性的 DOCX 输出

@p(alignment: .center)[这是一个显式居中的段落。]
```

这里同时演示了两种写法：顶部 `--- ... ---` 区块放声明，正文直接写普通文本、标题和列表；需要精确控制时用 `@p(...)` 等强类型构造器。

### 3. 编译

```bash
cargo run -- hello.wdsl --output hello.docx
```

成功时打印：

```text
wrote hello.docx
```

用 Microsoft Word、WPS 或 LibreOffice 打开输出文件。页码、总页数、目录和交叉引用由 consumer 打开文档时更新；编译器不自行分页。

### 4. 加入 JSON 参数

`report.wdsl`：

```text
---
params {
  customer: string,
  approved: bool = false,
  amount: decimal,
  lines: list<{ label: string, quantity: int }>
}
---

# @params.customer 报告

@if params.approved {
  状态：已批准；金额：@params.amount
} @else {
  状态：待审核
}

@for line in params.lines {
  @p[@line.label：@line.quantity]
}
```

`params.json`：

```json
{
  "customer": "Ada Lovelace",
  "approved": true,
  "amount": 120.50,
  "lines": [
    { "label": "Consulting", "quantity": 3 },
    { "label": "Support", "quantity": 1 }
  ]
}
```

编译：

```bash
cargo run -- report.wdsl --params params.json --output report.docx
```

JSON 根必须是 object。输入值会严格匹配 DSL schema；未知字段、缺失必填字段、重复 key、错误类型和非法 enum variant 都会成为源码诊断。

### 5. 使用图片

```text
@image(
  source: "logo.png",
  size: { width: 40mm, height: 20mm },
  alt: "Company logo",
)
```

```bash
cargo run -- report.wdsl --asset-root ./assets --output report.docx
```

`source` 是相对资源 key，不是 URL。内置 `FileSystemAssetStore` 拒绝绝对路径、`..` 穿越和符号链接逃逸。

## 一个接近真实业务的示例

下面组合参数、enum、纯函数、inline component、主题、样式、页面、页眉页脚、表格、内容控件、书签和交叉引用：

```text
---
enum Status { draft, approved, rejected }

params {
  customer: string,
  status: Status,
  show_details: bool = true,
  rows: list<{ label: string, quantity: int, price: decimal }>
}

metadata {
  title: "季度报告"
  author: ["Finance", "Operations"]
  language: "zh-CN"
}

theme {
  primary: #1F4E79
  fonts: { major: "Aptos Display", minor: "Source Han Sans SC" }
}

style report_title: paragraph {
  based_on: word.styles.normal
  font: { family: theme.fonts.major, size: 18pt, bold: true }
  color: theme.primary
  alignment: .center
  spacing: { after: 12pt }
  keep_with_next: true
}

fn line_total(quantity: int, price: decimal) -> decimal = quantity * price
component badge(label: string) -> inline [**@label**]
---

@section(
  page: {
    size: .a4,
    orientation: .portrait,
    margin: { top: 20mm, right: 20mm, bottom: 22mm, left: 20mm },
    header_distance: 12mm,
    footer_distance: 12mm,
    mirror_margins: false,
  },
  columns: { count: 1, separator: false },
) {
  @header {
    @p(alignment: .right)[@badge("Quarterly report")]
  }

  @footer {
    @p(alignment: .center)[第 @word.page() 页 / 共 @word.pages() 页]
  }

  @p(style: styles.report_title)[@params.customer 季度报告]

  @match params.status {
    .draft => { 状态：草稿 }
    .approved => { 状态：已批准 }
    .rejected => { 状态：已拒绝 }
  }

  详见 @word.ref("details")，第 @word.page_ref("details") 页。

  @bookmark("details")[明细表]

  @if params.show_details {
    @table(
      layout: .fixed,
      width: 100%,
      columns: [50%, 20%, 30%],
      alignment: .center,
      cell_margins: { top: 2pt, right: 3pt, bottom: 2pt, left: 3pt },
      borders: {
        top: { style: .single, size: 0.5pt },
        bottom: { style: .single, size: 0.5pt },
        inside_horizontal: { style: .single, size: 0.25pt },
        inside_vertical: { style: .single, size: 0.25pt },
      },
    ) {
      @thead(allow_split: false) {
        @cell[项目]
        @cell[数量]
        @cell[金额]
      }
      @for entry in params.rows {
        @row {
          @cell[@entry.label]
          @cell[@entry.quantity]
          @cell[@line_total(entry.quantity, entry.price)]
        }
      }
    }
  }

  @sdt.checkbox(
    checked: params.show_details,
    alias: "Show details",
    tag: "show_details",
  ) {
    包含明细
  }
}
```

## CLI

```text
word-dsl [OPTIONS] <INPUT>                   # 默认编译（向后兼容）
word-dsl build [OPTIONS] <INPUT>             # 编译生成 DOCX
word-dsl check [OPTIONS] <INPUT>             # 完整管线校验（不生成 DOCX）
word-dsl fmt [--check|--stdout|--stdin] [FILES...]  # 无损 CST 格式化
word-dsl lsp                                 # 启动 stdio LSP 服务端
```

| 参数 | 适用命令 | 含义 |
|---|---|---|
| `<INPUT>` | 默认 / `build` / `check` | 必填，UTF-8 Word DSL 源文件 |
| `-o, --output <FILE>` | 默认 / `build` | 输出 DOCX；默认把输入扩展名替换为 `.docx` |
| `--asset-root <DIR>` | 默认 / `build` / `check` | 图片资源根；默认是输入文件所在目录 |
| `--params <FILE>` | 默认 / `build` / `check` | JSON object 参数文件 |
| `--color <auto\|always\|never>` | 默认 / `build` / `check` | 终端诊断颜色模式，默认 `auto` |
| `--format <human\|json>` | 默认 / `build` / `check` | 诊断与结果输出格式，默认 `human`；`json` 输出稳定 schema v1（含字节、1-based 行列与 0-based UTF-16 范围） |
| `--check` / `--stdout` / `--stdin` | `fmt` | 分别用于 CI 格式检查、打印至 stdout 不改文件、从 stdin 格式化至 stdout |
| `-h, --help` / `-V, --version` | 全局 | 帮助与版本 |

```bash
# 编译生成 DOCX
word-dsl build invoice.wdsl \
  --params invoice.json \
  --asset-root ./assets \
  --output ./build/invoice.docx \
  --color always

# 仅校验并输出机器可读 JSON 诊断
word-dsl check invoice.wdsl --params invoice.json --format json

# 检查或原地格式化源文件（幂等且不改变编译后的 DOCX 字节）
word-dsl fmt --check invoice.wdsl
word-dsl fmt invoice.wdsl

# 启动编辑器 LSP 服务（stdin/stdout JSON-RPC）
word-dsl lsp
```

CLI 采用事务式输出：`build` 与原地 `fmt` 均在目标目录创建临时文件，写入并同步成功后才原子替换目标。源码诊断不会截断已有 DOCX；输入与输出解析到同一路径时直接拒绝。

### Neovim 集成

仓库内置零依赖 Neovim 插件 [`editors/nvim/`](editors/nvim/README.md)，开箱提供 `*.wdsl` 文件类型识别、双模式语法高亮、原生 Neovim 0.11+ `vim.lsp.config` 接入、`conform.nvim` 格式化配置以及 `:WordDslBuild` / `:WordDslCheck` / `:WordDslFormat` 命令。详细配置见 [`editors/nvim/README.md`](editors/nvim/README.md)。

## 语言模型

### 文件结构：两模式设计

源文件由清晰的**两种模式**构成：

1. **可选 Code preamble（文件首部 `--- ... ---`）**：纯代码模式，存放所有声明：`params`、`enum`、`let`、`fn`、`component`、`metadata`、`theme`、`style`、`numbering`、`data_store`。无需 `@` 前缀。
2. **Markup body（`---` 之后，或无 preamble 时的整个文件）**：面向写作的正文模式。普通文本、Markdown 标题（`#`）与列表（`-` / `1.`）直接书写；所有块级构造器、行内构造器、控制流、Word 域与插值都以单个 `@` 触发。

设计原则：

- **单一触发符 `@`**：Markup 中不会因英文词如 `section`、`table`、`paragraph` 或 `note` 出现在正文里而发生歧义；邮箱地址（如 `alice@example.com`，`@` 前紧跟 ASCII 字母数字）直接保留为普通文本。
- **统一的 `.variant` 点前缀**：所有内建枚举选项（`.a4`、`.center`、`.fixed`、`.single`、`.auto`、`.小四` 等）均使用 `.variant`；用户声明的 `enum` 同时支持上下文推导的 `.variant` 简写和全限定 `Status.variant`。
- **统一的 `{ key: value }` record**：所有嵌套配置 record 和数据 record 一律使用 `{ ... }`，`(...)` 仅用于表达式分组与参数列表。
- **编译期擦除**：声明、控制流与 callable 在进入文档 IR 前完成检查与有限展开；最终文档 IR 不含运行时 `@if`、`@for` 或表达式节点。

### 普通正文、段落与标题

```text
第一行
第二行

// 上面两行合成一个段落；独立注释行不输出
\@p [这一整行按普通正文输出。]
联系邮箱：alice@example.com

@p(alignment: .center, keep_with_next: true)[显式段落]

# 一级标题
## 二级标题
@heading(3)[三级标题]
@heading(level: 4)[四级标题]
```

规则：

- 源文件必须是 UTF-8。
- 空行终止隐式段落；连续 prose 行以空格连接。
- 独立 `//` 行是注释，正文中间的 `//` 是文字。
- 行首 `\` 取消一次行级标记识别；行内 `\@`、`\[`、`\]`、`\*`、`\_`、`\^`、`\~`、`\\` 转义单个标记字符。
- 行内方括号内容支持平衡嵌套的字面量方括号，例如 `@p[详见图 [1]]`。
- 可省略 `@document`；可省略显式 `@section`，此时使用不写 `w:sectPr` 的 consumer-default section。
- 同一 document 不能混用未分节的顶层正文与显式 `@section`。
- 标题级别是 `1..=9`；Markdown sugar 提供 `#` 到 `######`，显式形式支持 `@heading(3)[...]` 和 `@heading(level: 3)[...]`。

### 行内格式与插值

所有行内 `@` 构造器在普通 prose 段落、标题、列表项、表格单元格和 `@p[...]` 中均可一致使用。

| 语法 | 结果 |
|---|---|
| `**text**` | 粗体 |
| `*text*` | 斜体 |
| `__text__` | 单下划线 |
| `^text^` | 上标 |
| `~text~` | 下标 |
| `~~text~~` | 单删除线 |
| `@name` / `@a.b` / `@fn(args)` | 简洁值或 inline component 插值（紧邻中文也自动断词，如 `第@word.page()页`） |
| `@{ expression }` | 任意复杂表达式插值（运算符、负号、三元条件等） |
| `@span(styles.code)[text]` / `@span(style: styles.code)[text]` | typed character style span |
| `@span(color: #C7254E, bold: true)[text]` | 扁平直接格式 run（也支持 `font: { ... }`） |
| `@br` / `@br(clear: .all)` | 软换行（`w:br`，可选图文清除 `.none\|.left\|.right\|.all`） |
| `@tab` | 制表符（`w:tab`，配合段落 `tabs:` 制表位使用） |
| `@page_break` / `@column_break` | 独立分页符 / 分栏符（块级或行内均可用） |
| `@link("https://...", tooltip: "...")[text]` | 外部超链接（允许 `http`/`https`/`mailto`/`tel`）与内部书签链接 `@link(bookmark: "...")[text]` |

定界符可以嵌套：

```text
**粗体中的 *斜体* 与 __下划线__**，以及 @span(color: #C7254E, bold: true)[高亮文本]。
```

开始定界符后、结束定界符前不能是空白。未成对、空内容或交叉闭合的定界符按普通文本保留。

### 字面量与类型

| 类型 | 示例 | 说明 |
|---|---|---|
| `bool` | `true`、`false` | 不与数字互转 |
| `none` | `none` | 只用于 `option<T>` |
| `int` | `42`、`-7` | checked `i64` |
| `decimal` | `120.50` | 精确十进制定点，最多 38 位规范化 scale |
| `string` | `"text"`、`'text'` | 支持 `\n`、`\r`、`\t`、`\\`、`\"`、`\'`、`\u{...}` |
| `length` | `12pt`、`25mm`、`2.5cm`、`1in`、`50%` | 构造器按上下文限制绝对值或百分比 |
| color | `#1F4E79` | `#RRGGBB` |
| dot variant | `.a4`、`.center`、`.approved` | 内建枚举选项，或按预期类型推导的用户 enum variant |
| list | `[1, 2, 3]` | 同质不可变列表 |
| record | `{ name: "A", active: true }` | 有序具名字段 |
| closed range | `1..=3` | 两端都是非负整数字面量 |

参数 schema 类型：

```text
string
bool
int
decimal
DeclaredEnum
option<T>
list<T>
{ field: T, ... }
```

```text
---
params {
  name: string,
  enabled: bool = true,
  count: int,
  amount: decimal,
  nickname: option<string>,
  tags: list<string>,
  address: {
    city: string,
    postcode: option<string>,
  }
}
---
```

约束：

- 参数字段必须显式标注类型。
- default 必须是同类型常量；可引用 `.variant` 或 `Enum.variant`，不能引用 `params` 或 `let`。
- list 同质，record 字段名唯一，所有绑定不可变。
- `option<T>` 当前不能嵌套；缺失且无 default 的 option 归一化为 `none`。
- enum 的 JSON 值是裸 variant 字符串，例如 `Status.approved` 对应 `"approved"`。
- 当前无十六进制/指数数值、raw string、类型别名或隐式类型转换。

### 参数、表达式与有限展开

```text
---
enum Trend { up, flat, down }

params {
  trend: Trend,
  nickname: option<string>,
  items: list<{ name: string, active: bool }>
}

let display_name = params.nickname ?? "anonymous"
let active = [item for item in params.items if item.active]
let doubled = [value * 2 for value in 1..=3]
let is_up = params.trend == .up
---

@match params.trend {
  .up => { 增长：@display_name }
  .flat => { 持平 }
  Trend.down => { 下降 }
}

@for item in active {
  @p[@item.name]
}
```

当前 expression 支持：

- scalar/list/record/enum/option 字面量（包含上下文推导的 `.variant`）；
- `params.name`、局部名、record member；
- 一元 `!`、一元 `-`；
- `+`、`*`；
- `==`、`!=`（支持同类型基础值及同类型 enum，包含 `params.trend == .up` 与 `.up == params.trend`）、`<`、`<=`、`>`、`>=`；
- `&&`、`||`；
- option coalesce `??` 和 optional member `?.`；
- expression `if`、enum/option `match`；
- 纯函数调用、list comprehension、闭区间。

`+` 接受同类型数值或 string；`*` 接受同类型数值，并支持 `int * decimal -> decimal`。插值接受 string、int、decimal、enum 与 present option 的 canonical text；bool、none 和 collection 不能直接插值。

控制流规则：

- enum `match` / `@match` 必须穷尽，或提供 `_`；variant 可写 `.variant` 或 `Type.variant`。
- option `match` / `@match` 使用 `none`、单名 present binding 或 `_`（不接受 `.none`）。
- `@for` 只遍历 list，保持输入顺序。
- comprehension 只有一个 binding，可带一个 `if` predicate。
- `start..=end` 当前只接受非负 `i64` 字面量；`start > end` 得到空 list。
- 没有 mutation、`while`、`break`、`continue`、动态 range bound 或宿主回调。

### 纯函数与组件

```text
---
fn double(value: int) -> int = value * 2
fn repeat(value: int, other: int = value) -> int = value + other

component badge(label: string) -> inline [**@label**]

component line(label: string, amount: int = 3) -> blocks {
  @p[@badge(label) = @double(amount)]
}
---

@document {
  @line("A", amount: 5)
  Status: @badge("approved")
}
```

- `fn` 返回数据，body 是纯表达式。
- `component ... -> inline [...]` 只能在行内 `@` 插值位置调用。
- `component ... -> blocks { ... }` 只能作为独立 `@name(...)` block 调用。
- 参数可 positional、named、default；named 参数之后不能再写 positional。
- default 只能引用更早的 callable 参数。
- callable 不是一等值；直接递归、互递归和 function/component 混合调用环都在编译期拒绝。

## 文档构造器

### Document、section 与页面

```text
@document {
  @section(
    page: {
      size: .a4,
      orientation: .landscape,
      margin: { top: 20mm, right: 21mm, bottom: 22mm, left: 23mm },
      header_distance: 12mm,
      footer_distance: 13mm,
      gutter: 5mm,
      mirror_margins: true,
    },
    columns: { count: 3, spacing: 12mm, separator: true },
    line_numbering: { count_by: 5, start: 0, restart: .page, distance: .auto },
  ) {
    @p[横向三栏正文]
  }
}
```

`@section` 参数：

| 参数 | 值与约束 |
|---|---|
| `page.size` | 必填：`.a3\|.a4\|.a5\|.letter\|.legal\|.tabloid`，或 `{ width:, height: }` |
| `page.orientation` | `.portrait\|.landscape`；预设横向自动交换宽高 |
| `page.margin` | 必填：统一非负绝对长度，或完整 `top/right/bottom/left` record |
| `header_distance` / `footer_distance` | 非负绝对长度；默认各 `0.5in` |
| `gutter` | 非负绝对长度；默认 `0` |
| `mirror_margins` | bool；显式 `false` 也保留 |
| `columns` | integer `1..=45`，或 `{ count:, spacing:, separator: }` |
| `line_numbering` | `count_by: 1..=100`、`start: 0..=32767`、`restart: .continuous\|.page\|.section`、`distance: .auto\|length` |
| `break_type` | `.next_page\|.continuous\|.even_page\|.odd_page`；作用于该节的 `<w:type>`（省略时保持非末节 `nextPage` 默认行为） |
| `page_numbering` | `{ format: .decimal\|.upper_roman\|.lower_roman\|.upper_letter\|.lower_letter, start: 0..=32767 }`（至少提供一项） |

自定义纸张宽高必须是正绝对长度且换算后位于 `1..=31680` twips。当前栏均等宽。

### 页眉与页脚

```text
@section(page: { size: .a4, margin: 20mm }, break_type: .odd_page, page_numbering: { format: .upper_roman, start: 1 }) {
  @header { @p[默认页眉] }
  @header(.first) {}
  @footer(.even) { @p[偶数页 @word.page()] }
  @p[正文]
}
```

- 只能位于显式 `@section`；省略参数时默认为 `.default`，也支持位置参数 `.default|.first|.even` 或具名参数 `kind: .default|.first|.even`。
- 每节每种 header/footer slot 最多一个；未声明时继承上一节同 slot，首节未声明则为空。
- 显式空体 `@header {}` / `@footer {}`（含 `.first`/`.even`）会生成含空 `<w:p></w:p>` 的独立 header/footer part，用于断开 `linkToPrevious` 继承。
- `.first` 自动启用首页不同；任意 `.even` slot 自动启用奇偶页不同。
- 每个 slot 是独立 story 和 OOXML part；图片 relationship 属于实际引用它的 story。

### 多级列表、自定义编号与标题自动编号

Markdown 缩进嵌套与显式 `@list` / `@item` 均可表达最多 9 级（`ilvl 0..=8`）多级列表，支持块级 `@item { ... }`、列表内 `@if`/`@for`/`@match` 控制流、`id:`/`continue_from:` 跨段落续编，以及顶部 `numbering` 方案声明与标题自动编号：

```text
---
numbering legal {
  apply_to_headings: true,
  levels: [
    { format: .chinese_counting, text: "第%1条", suffix: .space, indent: 24pt, hanging: 12pt },
    { format: .decimal, text: "%1.%2", restart: 1, suffix: .space },
    { format: .lower_letter, text: "(%3)", restart: false, suffix: .nothing },
  ]
}
---

- 第一层
  - 第二层（自动切换为 ◦）
    1. 混合有序子项
- 回到第一层

@list(numbering.legal, id: "clauses") {
  @item {
    第一条主段。

    续段自动对齐至当前层级缩进。

    @list {
      @item[子条款 1.1]
    }
  }
}

中间穿插正文或表格。

@list(continue_from: "clauses") {
  @item[续编下一条]
}

@list(format: .lower_roman, text: "(%1)", start: 3) {
  @item[从 (iii) 开始的单级自定义列表]
}
```

核心规则：

- `numbering <name> { levels: [...], apply_to_headings: bool }` 声明 1–9 级编号方案；全文档最多一个 `apply_to_headings: true`（存在标题时才按需绑定 `Heading1..HeadingN` 样式与 `word/numbering.xml`）。
- 支持 13 种编号格式：`.bullet`、`.decimal`、`.decimal_zero`、`.lower_roman`、`.upper_roman`、`.lower_letter`、`.upper_letter`、`.chinese_counting`、`.chinese_counting_thousand`、`.chinese_legal`、`.ideograph_traditional`、`.ideograph_enclosed_circle`、`.none`。
- 每级支持 `format`（必填）、`text`（`%1`..`%k` 模板，校验不越级）、`start`（非 `.bullet`/`.none`）、`alignment: .left|.center|.right`、`suffix: .tab|.space|.nothing`、`indent`、`hanging`、`restart: false | <父级 1-based 编号>`。
- `@list(...)` 支持位置参数（`.unordered`/`.ordered` 或 `numbering.<name>`）与具名参数 `kind`、`numbering`、`format`、`text`、`start`、`id`、`continue_from`；嵌套 `@list { ... }` 可省略参数直接继承父列表下一级。
- `id:` 与 `continue_from:` 仅用于同 story 顶层列表，复用同一 `w:numId` 实现跨段落、跨表格与跨节续编。

### 分页符、分栏符、软换行、制表符与超链接

```text
@page_break
@column_break

第一行@br()第二行@br(clear: .all)清除环绕
@p(tabs: [{ position: 3in, alignment: .end, leader: .dot }])[条目@tab()¥100]

访问 @link("https://example.com", tooltip: "主页")[**示例站点**] 或跳转至 @link(bookmark: "details")[明细表]。
```

- `@page_break` / `@column_break` 既可独立成块（生成独立断页/断栏段落），也可写在行内；`@br` 可带 `clear: .none|.left|.right|.all`；`@tab` 发出 `w:tab`（在中文/字母紧邻时可写 `@br()` / `@tab()` 显式结束标识符）。
- `@link` 支持外部目标（位置字符串或 `url: "..."`，限定 `http://`、`https://`、`mailto:`、`tel:`，按 story 局部去重生成 external relationship）和内部书签目标（`bookmark: "..."`，支持前向引用），可选 `tooltip: "..."`；禁止嵌套 `@link` 或将 `@link` 放进 `@ins`/`@del` 内。

### 表格

表格统一使用结构化 body 语法（`@thead` / `@row` / `@cell`）：

```text
@table(layout: .fixed, width: 100%, columns: [2in, 1in]) {
  @thead(allow_split: false) {
    @cell[Name]
    @cell[Quantity]
  }

  @for entry in params.rows {
    @row {
      @cell {
        @p[**@entry.name**]
      }
      @cell[@entry.quantity]
    }
  }
}
```

跨行跨列合并示例：

```text
@table(layout: .autofit, width: 100%, columns: [40mm, .auto, 25%]) {
  @thead {
    @cell[区域]
    @cell[说明]
    @cell[占比]
  }
  @row {
    @cell[华东]
    @cell[重点区域]
    @cell[50%]
  }
  @row {
    @cell(row_span: 2, column_span: 2)[跨两行两列]
    @cell[右上]
  }
  @row {
    @cell[右下]
  }
}
```

核心规则：

- `columns` 必填且非空；宽度为 `.auto`、正绝对长度或 `0% < n <= 100%`。
- `layout` 为 `.fixed|.autofit`；全绝对列默认 `.fixed`，含 `.auto`/percent 默认 `.autofit`；`.fixed` 不接受 `.auto` 列。
- `width` 可省略，或为 `.auto`、正绝对长度、百分比。
- body 可在 table/row 层使用有限 `@if`、`@match`、`@for`。
- `@thead` 最多一个，必须在实际展开的 data `@row` 之前。
- `@cell[inline]` 生成单段落；`@cell { blocks }` 可含段落、列表、嵌套表格、图片、文本框和 block 内容控件。
- 只声明 merge 起点，不写纵向 continuation placeholder；编译器检查 span 越界、交叉占用和行形状。
- 空循环可以产生零 data row；header-only 合法，无任何语义行的表格非法。

Table/row/cell 直接格式：

```text
@table(
  columns: [50%, 50%],
  alignment: .center,
  indent: 12pt,
  direction: .rtl,
  cell_spacing: 2pt,
  cell_margins: { top: 2pt, left: 4pt, bottom: 2pt, right: 4pt },
  borders: {
    top: { style: .single, size: 0.5pt, color: #1F4E79 },
    inside_horizontal: { style: .dashed },
    inside_vertical: { style: .dotted },
  },
  shading: { fill: #DDEEFF, pattern: .clear },
) {
  @row(height: { value: 20pt, rule: .exact }, allow_split: false) {
    @cell(
      vertical_alignment: .center,
      text_direction: .vertical,
      wrap: false,
      fit_text: true,
    )[值]
    @cell[另一个值]
  }
}
```

| 层级 | 属性 |
|---|---|
| `@table` | `alignment: .start\|.center\|.end`、`indent`、`direction: .ltr\|.rtl`、`cell_spacing`、`cell_margins`、`borders`、`shading` |
| `@row`/`@thead` | `height: length` 或 `{ value:, rule: .at_least\|.exact }`、`allow_split`、`sdt` |
| `@cell` | `row_span`、`column_span`、`margins`、`borders`、`shading`、`vertical_alignment`、`text_direction`、`wrap`、`fit_text`、`sdt` |

### 图片

```text
@image(
  source: "logo.png",
  size: { width: 40mm },
  alt: "Company logo",
  alignment: .center,
  keep_with_next: true,
)

签名：@image(source: "sig.png", size: { height: 12pt }, alt: "Signature")
```

- `source`、`size`、`alt` 必填。`size` 接受 `{ width:, height: }`、`{ width: }` 或 `{ height: }`（单边提供时自动读取 PNG `IHDR` / JPEG `SOF*` 像素比例并按精确整数四舍五入推导另一边，单位为正 `pt|mm|cm|in`）。
- 独立成行的 `@image(...)` 为块级图片，额外支持可选 `alignment: .left|.center|.right` 与 `keep_with_next: bool`（便于图文不分离）。
- 嵌入正文、`@p[...]`、`@cell[...]`、`@header`/`@footer`、`@footnote`/`@endnote`、`@link[...]` 等行内位置的 `@image(...)` 为行内绘图（禁止块级专属参数 `alignment`/`keep_with_next`，禁止放入 `@ins`/`@del` 修订内）。
- 当前只接受 PNG/JPEG；相同字节复用 media part，但每次出现都有独立稳定的 drawing ID、part 局部 relationship 与 alt text。不支持 URL、SVG、crop、rotation、effect、浮动图片或自动题注。

### 文本框

```text
@textbox(
  width: 140pt,
  height: 70pt,
  x: -10pt,
  y: 8pt,
  horizontal_relative_to: .margin,
  vertical_relative_to: .paragraph,
  wrap: .square,
  wrap_margins: { top: 4pt, right: 5pt },
  margins: { top: 3pt, right: 6pt, bottom: 3pt, left: 6pt },
  z_index: 2,
  allow_overlap: true,
  lock_anchor: true,
  lock_position: true,
  lock_size: false,
  visible: true,
  name: "旁注",
) {
  @p[文本框正文]
}
```

`width`/`height` 必填。`x`/`y` 是 signed 绝对长度，默认 `0pt`。水平参考系：`.page|.margin|.column|.character`；垂直参考系：`.page|.margin|.paragraph|.line`。`wrap` 支持 `.none|.square|.tight|.through|.top_and_bottom|.behind_text|.in_front_of_text`。body 是独立 story，不能嵌套文本框。

### 脚注与尾注

```text
正文说明@footnote {
  脚注正文，可含 **格式**、列表、表格、图片和域。
}。

补充说明@endnote {
  @p[尾注正文。]
}。
```

`@footnote` / `@endnote` 只允许作为主文档 inline content，body 必须非空。脚注/尾注按引用顺序从 OOXML ID 1 分配并自动生成 separator。当前无自定义 marker、节级编号策略或 continuation notice。

## 格式与样式

### Metadata 与 theme

在顶部 `--- ... ---` Code preamble 中声明：

```text
---
metadata {
  title: "季度报告"
  author: ["Alice", "Bob"]
  language: "zh-CN"
}

theme {
  primary: #1F4E79
  fonts: { major: "Aptos Display", minor: "Source Han Sans SC" }
}
---
```

- `metadata.title` 是非空 string。
- `author` 是保持顺序的非空 string list，合并写入 `dc:creator`。
- `language` 是合法 BCP 47 language tag。
- metadata 当前只生成 `docProps/core.xml`；不生成 created/modified/revision 等动态字段。
- theme 可定义 `primary` 与 major/minor 字体；只在实际引用时生成 theme part。

### Paragraph 与 character style

```text
---
style word.styles.normal: paragraph {
  font: { family: { ascii: "Times New Roman", east_asia: "宋体" }, size: 12pt }
  spacing: { before: 0pt, after: 0pt, line: { exact: 20pt } }
}

style word.styles.heading1: paragraph {
  font: { family: { east_asia: "黑体" }, size: 16pt, bold: true }
  alignment: .center
  page_break_before: true
}

style body: paragraph {
  based_on: word.styles.normal
  font: { family: theme.fonts.minor, size: 10pt }
  color: #222222
  spacing: { after: 6pt }
  widow_control: true
}

style code: character {
  family: "Cascadia Mono"
  size: 9pt
  color: theme.primary
}
---

@p(style: styles.body)[正文 @span(styles.code)[let x = 1]]
@p[@span(family: "Aptos", size: 11pt, bold: true, color: #C7254E)[直接格式]]
```

- 支持通过 `style word.styles.normal: paragraph { ... }` 和 `style word.styles.heading1..heading9: paragraph { ... }` 定制 Word 内建的 `Normal` 与 `Heading1`–`Heading9` 样式（`Normal` 不可设置 `based_on`；`HeadingK` 自动保留 `outlineLvl`、默认 `keepNext`/`keepLines` 及与 `numbering { apply_to_headings: true }` 的绑定）。
- 自定义 style 名不能重复，也不能与内建 `word.styles.*` 冲突。自定义 paragraph style 当前只支持 `based_on: word.styles.normal`；character style 当前没有 `based_on`，支持直接扁平书写字体属性（也兼容 `font: { ... }`，但同一属性不可同时出现在两处）。样式 ID 按源码顺序稳定分配。
- `spacing.before`、`spacing.after`、`indentation.{start,end,first_line,hanging}` 接受 `0pt`/`0mm`/`0cm`/`0in`（显式输出 `0` 覆盖继承样式值）。

`@span` 接受可选的位置/具名 `style`、扁平字体属性、`font: { ... }` 与 `color`，至少需要其中一项。直接格式写入正文 run 的 `w:rPr`，不会为了临时格式创建 `word/styles.xml` 条目；与 `style` 同时使用时按 Word 级联规则覆盖命名字符样式。嵌套直接格式逐字段继承，最内层显式值胜出；`**`、`*`、`__`、上下标和删除线 sugar 遵循同一规则。

### 字符格式

字体属性可用于 paragraph/character style（`font: { ... }`，character style 也可扁平书写），也可用于 `@span(...)` 的 run 直接格式：

```text
{
  family: "Aptos",
  size: 11pt,
  bold: true,
  italic: false,
  underline: .single,
  underline_color: #1F4E79,
  baseline: .superscript,
  strikethrough: false,
  double_strikethrough: false,
  emphasis_mark: .dot,
  scale: 100%,
  spacing: 0pt,
  position: 0pt,
  all_caps: false,
  small_caps: false,
  outline: false,
  shadow: false,
  emboss: false,
  imprint: false,
  hidden: false,
  kerning: 12pt,
  highlight: .yellow,
}
```

常用 enum：

- `size`: 除 `pt` 数值外还支持中文字号 `.初号` 到 `.八号`（如 `.小四`、`.五号`）
- `underline`: `.none|.single|.words|.double|.thick|.dotted|.dotted_heavy|.dash|.dashed_heavy|.dash_long|.dash_long_heavy|.dot_dash|.dash_dot_heavy|.dot_dot_dash|.dash_dot_dot_heavy|.wave|.wavy_heavy|.wavy_double`
- `baseline`: `.normal|.superscript|.subscript`
- `emphasis_mark`: `.none|.dot|.comma|.circle|.under_dot`
- `color` / `underline_color`: `.auto`、`#RRGGBB`、`theme.primary`

互斥和规范化规则在编译期检查，例如 single/double strikethrough、all/small caps、emboss/imprint；`false` 会按 OOXML on/off 语义保留，而不是当作缺省。

### 段落格式

```text
@p(
  style: styles.body,
  alignment: .justified,
  direction: .ltr,
  text_direction: .horizontal,
  outline_level: .body,
  indentation: { start: 12pt, end: 6pt, first_line: 18pt },
  spacing: { before: 6pt, after: 8pt, line: { multiple: 1.5 } },
  keep_with_next: true,
  keep_together: true,
  widow_control: true,
  page_break_before: false,
  snap_to_grid: true,
  line_numbering: .include,
  hyphenation: .auto,
  text_alignment: .baseline,
  borders: { bottom: { style: .single, size: 0.5pt } },
  shading: { fill: #FFFFCC, pattern: .clear },
  tabs: [{ position: 2in, alignment: .center, leader: .dot }],
)[正文]
```

主要值域：

- `alignment`: `.left|.center|.right|.justified|.distributed`
- `direction`: `.ltr|.rtl`
- `text_direction`: `.horizontal|.vertical|.bottom_to_top|.horizontal_rotated|.vertical_rotated|.vertical_left_to_right_rotated`
- `outline_level`: `.body|1..=9`
- `indentation`: `start`、`end`、`first_line`/`hanging`（以及字符单位 `start_chars`/`end_chars`/`first_line_chars`/`hanging_chars`）
- `spacing.line`: `{ multiple: positive }` 或 `{ exact|at_least: positive length }`
- `line_numbering`: `.include|.suppress`
- `hyphenation`: `.auto|.none`
- `text_alignment`: `.auto|.top|.center|.baseline|.bottom`
- 东亚排版 bool：`auto_space_latin_asian`、`auto_space_asian_numbers`、`kinsoku`、`overflow_punctuation`、`top_line_punctuation`、`word_wrap`、`adjust_right_indent`
- 其他 bool：`contextual_spacing`、`snap_to_grid`、`keep_with_next`、`keep_together`、`widow_control`、`page_break_before`

Paragraph border 方位：`top|left|bottom|right|between|bar`；table/cell 另有各自方位。每边可设置 `size`、`space`、`color`，style 使用以下 OOXML `ST_Border` 标准线型：

- 基础：`.none|.single|.thick|.double|.dotted|.dashed|.wave`；
- 复合多线：`.triple|.thin_thick_small_gap|.thick_thin_small_gap|.thin_thick_thin_small_gap|.thin_thick_medium_gap|.thick_thin_medium_gap|.thin_thick_thin_medium_gap|.thin_thick_large_gap|.thick_thin_large_gap|.thin_thick_thin_large_gap|.double_wave`；
- 其他标准线型：`.dot_dash|.dot_dot_dash|.dash_small_gap|.dash_dot_stroked|.three_d_emboss|.three_d_engrave|.outset|.inset`。

Shading record 为 `{ fill:, color:, pattern: }`；`pattern` 支持 `.clear|.solid|.percent_5|.percent_10|.percent_20|.percent_25|.percent_50|.percent_75`。

Tab record 为 `{ position:, alignment:, leader: }`；alignment 是 `.start|.center|.end|.decimal|.bar|.clear`，leader 是 `.none|.dot|.hyphen|.underscore|.heavy|.middle_dot`。

## Word 动态能力与协作标记

### 页码、目录与交叉引用

```text
第 @word.page() 页，共 @word.pages() 页

@word.toc(
  levels: 1..=3,
  include_page_numbers: true,
  hyperlinks: true,
)

@bookmark("sales_table")[销售表]
见 @word.ref("sales_table")，第 @word.page_ref("sales_table") 页。

// 页眉动态抓取当前章节标题（STYLEREF）
@word.style_ref(word.styles.heading1, number: true) @word.style_ref(word.styles.heading1)
```

- `@word.page()` / `@word.pages()` 生成 PAGE / NUMPAGES simple field。
- `@word.toc(...)` 生成 TOC complex field，当前只接受 literal 参数。
- `@word.style_ref(style, number: bool)` 生成 `STYLEREF` simple field：目标接受 `word.styles.heading1`..`word.styles.heading9`（输出与语言无关的 `STYLEREF 1`..`9`）、`word.styles.normal`（`STYLEREF "Normal"`）或自定义段落样式 `styles.<name>`（`STYLEREF "<name>"`）；`number: true` 追加 `\n` 开关抓取段落编号。
- `@bookmark("...")[...]`、`@word.ref("...")`、`@word.page_ref("...")` 均同时支持位置参数和具名参数 `name: "..."`。
- 书签名按 Word 约束规范化并确保唯一；引用必须解析到主文档书签。
- 编译器写 dirty field 与 `w:updateFields`，不计算 cached result、不分页。

### 批注

```text
Before @comment(author: "Alice", initials: "AL", date: "2026-08-25T10:30:00Z")[review this] {
  @p[批注正文。]
} after.
```

`author` 必填，`initials` 与 RFC 3339 `date` 可选。当前是 legacy comment；无 reply/thread/resolved/people/reaction/durable ID。

### 插入与删除修订

```text
@del(author: "Alice", date: "2026-08-25T10:30:00Z")[old text]@ins(author: "Bob")[new **text**]
```

只支持 main story、同段、非空 inline insertion/deletion。删除使用 `w:delText`。当前不启用 `w:trackRevisions`，不支持 move、属性/表格修订或接受/拒绝修订。

## 内容控件与 Custom XML

### Data store

在顶部 `--- ... ---` Code preamble 中声明：

```text
---
data_store project {
  item_id: "{B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B}"
  xml: "<project><customer>Acme</customer></project>"
  schemas: ["urn:example:project"]
}
---
```

`item_id` 是文档内唯一 UUID；`xml` 必须有一个根元素。解析策略拒绝 DTD、entity declaration、external entity、URI resolution 和非 UTF-8 encoding declaration。Data store 只用于持久化和 SDT binding，不参与 DSL 控制流。

### Placement

```text
Customer: @sdt.plain_text(alias: "Customer")[Acme]

@sdt.rich_text(appearance: .tags) {
  @p[Rich body]
}

@table(columns: [1in]) {
  @row(sdt: { kind: .plain_text, alias: "Row" }) {
    @cell(sdt: { kind: .plain_text })[cell]
  }
}
```

Inline control 用 `@sdt.<kind>(...)[...]` 包装同段 inline 内容；block control 用 `@sdt.<kind>(...) { ... }` 包装 blocks；row/cell 使用 `sdt: { kind: .<kind>, ... }` property。`repeating_section` 和 `repeating_section_item` 只允许 block placement。

### 属性与 kind

公共属性：

| 属性 | 值 |
|---|---|
| `kind` | `@sdt.<kind>` 由指令名指定；row/cell `sdt: { kind: .<kind>, ... }` 中必填 |
| `id` | `1..=1073741823`；省略时稳定自动分配 |
| `alias`, `tag`, `placeholder` | string |
| `lock` | `.unlocked\|.content\|.control\|.both` |
| `temporary` | bool，可引用当前实例表达式 |
| `appearance` | `.bounding_box\|.tags\|.hidden` |
| `color` | `#RRGGBB` |
| `store` + `xpath` | 引用已声明 data store；必须同时出现 |
| `prefix_mappings` | string；只能随 data binding 出现 |

| `kind` | 专属属性 |
|---|---|
| `rich_text` | 无 |
| `plain_text` | `multiline: bool` |
| `combo_box`, `drop_down_list` | `items`、`last_value` |
| `date` | `full_date`、`date_format`、`language` |
| `picture` | 无 |
| `checkbox` | `checked`、checked/unchecked symbol 与 font |
| `group` | 无 |
| `building_block` | `gallery`、`category` |
| `equation`, `citation`, `bibliography` | 无 |
| `repeating_section` | `section_title`、`allow_insert_delete` |
| `repeating_section_item` | 无 |

```text
@sdt.combo_box(
  items: ["Red", { display: "Green", value: "g" }],
  last_value: "g",
) {
  @p[Pick a color]
}

@sdt.checkbox(
  checked: true,
  checked_symbol: "☒",
  checked_font: "Wingdings",
  unchecked_symbol: "☐",
  unchecked_font: "Wingdings",
) {
  @p[I agree]
}
```

`items` 必须非空。`full_date` 是 RFC 3339 timestamp。Checkbox symbol 是单个 BMP 字符。`checked`、`multiline`、`temporary`、`allow_insert_delete` 可以使用当前实例中的 bool 表达式；其他 constructor 属性仍是静态值。

## Rust 库 API

公开入口位于 `word_dsl` crate：

```rust
use std::fs;
use std::io::Cursor;

use word_dsl::{Compiler, FileSystemAssetStore, InputValues};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = fs::read_to_string("report.wdsl")?;
    let inputs = InputValues::from_json_str(
        r#"{"customer":"Ada","approved":true,"amount":12.50,"lines":[]}"#,
    )?;
    let assets = FileSystemAssetStore::new(".")?;

    let success = Compiler::new().build_with_inputs(
        &source,
        &inputs,
        &assets,
        Cursor::new(Vec::new()),
    )?;

    println!("parts: {:?}", success.manifest().entries());
    fs::write("report.docx", success.into_output().into_inner())?;
    Ok(())
}
```

### Compiler

```rust
Compiler::new()

compiler.build(source, output)
compiler.build_with_assets(source, assets, output)
compiler.build_with_inputs(source, inputs, assets, output)

compiler.check(source)
compiler.check_with_assets(source, assets)
compiler.check_with_inputs(source, inputs, assets)
compiler.check_for_editor(source, assets)
```

`output` 实现 `Write + Seek`，例如 `Cursor<Vec<u8>>`、`File` 或 `NamedTempFile`。

- `build` / `build_with_assets` / `build_with_inputs`：编译并写出确定性 DOCX。
- `check` / `check_with_assets` / `check_with_inputs`：执行完整编译管线（Syntax → Frontend → Core → HIR → MIR → LIR）而不写 ZIP。
- `check_for_editor`：面向 IDE/LSP 的实时检查模式，为缺失必填 `params` 合成确定性类型匹配占位值，使下游样式、编号、表格、书签与超链接诊断无需 `params.json` 即可暴露。
- 成功返回 `BuildSuccess<W>`；`manifest()` 给出稳定 ZIP entry 顺序，`into_output()` 取回 writer。
- `BuildError::InvalidSource` 持有 diagnostics 和完全未写入的 output。
- `BuildError::Emit` 表示 XML/ZIP writer 失败；writer 可能已有 partial archive，不能作为 DOCX 使用。

### 格式化器、JSON 诊断与 LSP

```rust
use word_dsl::{DiagnosticReport, Formatter, LspServer};

let formatted = Formatter::new().format(source);
assert!(Formatter::new().check(&formatted));

let report = DiagnosticReport::new(Some("doc.wdsl"), source, &diagnostics);
println!("{}", report.to_json());

// 启动 stdio LSP 或通过 LspServer::run(connection) 驱动内存传输测试
// LspServer::stdio()?;
```

### InputValues

```rust
use word_dsl::{DecimalValue, InputValues};

let mut inputs = InputValues::new();
inputs
    .insert("customer", "Ada")
    .insert("approved", true)
    .insert("count", 3_i64)
    .insert("amount", DecimalValue::new(12_500, 2)?);
```

也可以用 `InputValues::from_json_str` 递归构造 list、record、option 和 enum。重复 JSON key 不会被 parser 静默覆盖，而会进入 compiler diagnostics。

### AssetStore

```rust
pub trait AssetStore {
    type Error: std::fmt::Display;
    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error>;
}
```

自定义 store 可以从数据库、内存或受控对象存储加载字节；授权、缓存和 I/O 策略由实现者负责。Compiler 把 key 当作不透明字符串，不自行访问文件系统或网络。

### 诊断

```rust
use std::io::Cursor;
use word_dsl::{BuildError, Compiler};

let result = Compiler::new().build(
    "@section(page: { size: .a4 }) { @p[x] }",
    Cursor::new(Vec::new()),
);

if let Err(BuildError::InvalidSource(failure)) = result {
    for diagnostic in failure.diagnostics() {
        eprintln!(
            "{}: {} at {:?}",
            diagnostic.code().as_str(),
            diagnostic.message(),
            diagnostic.primary_span(),
        );
    }
    assert!(failure.into_output().into_inner().is_empty());
}
```

每个源码错误有稳定 `DiagnosticCode`、message 和 UTF-8 byte `SourceSpan`。CLI 使用 `annotate-snippets` 渲染 rustc 风格源码片段。

## 编译器保证

### 确定性

Emitter 固定：

- ZIP entry 顺序、timestamp、compression method/level、Unix permission bits；
- part 名称、relationship ID、namespace prefix；
- XML element/schema 顺序与 attribute 顺序；
- 自动分配的 bookmark/comment/revision/content-control/drawing ID。

相同计划在相同 crate 版本和 target 下产生相同字节。Word 打开后更新 dirty field、重新分页或保存文件造成的变化不属于此保证。

### 按需生成

Package planner 只生成实际使用的 part：无 style/theme 时没有 `word/styles.xml`/`word/theme/theme1.xml`；无 dirty field 时没有 `word/settings.xml`；无图片时没有 media；note/comment/relationship 也只进入引用它们的 story。

### 编译前拒绝

以下问题在 emitter 前报告：

- 语法错误、未知/重复/缺失参数、类型不匹配、不穷尽 match；
- 递归 callable graph、数值溢出、非法值域、不可精确换算的 Word 单位；
- 表格 span 越界、交叉占用、不完整行；
- 未定义/重复书签、非法 cross-story 内容；
- 非法 XML 1.0 字符、无效图片、Custom XML DTD/entity/encoding；
- 展开、集合、调用、深度或表格 occupancy 预算耗尽。

### 安全边界

- 有限求值器没有时钟、随机数、环境变量、网络、动态 import/eval/reflection 或任意宿主回调。
- 合法循环只遍历已存在的有限 list/range，且受到编译总预算限制。
- 用户不能注入 raw OOXML、raw field instruction、relationship ID、part URI/content type 或外部 relationship。
- 当前不生成宏、ActiveX、数字签名、IRM 或加密包。
- Custom XML 是业务 payload，不是 OOXML 注入点；拒绝 DTD/entity 和非 UTF-8 声明。

## 当前限制

以下边界会显式报错或没有对应语法，不会被静默降级。

### 语言与数据

- 无 import、模块、type alias、CSV/JSON data loader、dict/data-table。
- 无独立 linter、跨文件 LSP workspace indexing 或 Code Action 自动修复（单文件 lossless CST formatter、stdio LSP 与 JSON 诊断已可用）。
- 无二元 `-`、`/`、`in`、下标、半开 range、动态 range bound、通用 collection builtin。
- 无递归、mutation、while、break/continue、泛型、重载、一等函数。
- Metadata、style 和多数 constructor 属性仍要求静态值；动态 constructor bool 当前仅覆盖部分内容控件属性。

### 文档与排版

- 只输出 Transitional；尚未开放 document compatibility/default policy。
- 分栏仅等宽；无独立 symbol 构造器。
- 无 figure/caption/SEQ、自动题注或 TOC cached result。
- 无公式/OMML、图表、SmartArt、普通 shape、图形组合、OLE/嵌入对象。
- 图片仅支持块级/行内 PNG/JPEG（含单边等比缩放、块级对齐与 `keep_with_next`）；无 SVG、浮动图片、裁剪、旋转、effect 或自动题注。
- 文本框是当前唯一浮动 shape，且不能嵌套。
- 无完整 table style、`tblLook` 条件样式、自定义 style 间任意继承/next/link、完整主题色槽或 `docDefaults`。

### Word 动态、协作与兼容

- 域只支持 PAGE、NUMPAGES、TOC、REF、PAGEREF、STYLEREF；无 DATE、MERGEFIELD、DOCVARIABLE 或 raw field。
- 编译器不执行分页、不计算域、不生成 cached result。
- 无 mail merge data source。
- Legacy comment 无 reply/thread/resolved/people/reaction/durable ID。
- Revision 只支持 main-story 同段 insertion/deletion；无 move、属性/表格修订、接受/拒绝和后续修订跟踪。
- Footnote/endnote 无自定义 marker、节级编号或 continuation notice。
- Picture/equation/citation/bibliography SDT 只表达 kind，不自动生成相应业务内容。
- 无 Strict、`.docm`、VBA、ActiveX、数字签名、IRM、加密或 embedded package（仅外部超链接生成受 allowlist 校验的 external relationship）。
- 无现有 DOCX 导入、编辑、合并或 round-trip fidelity。
- 不保证 Word/WPS/LibreOffice 的分页一致；字体、版本、平台和打印机都会影响布局。
- OOXML schema validation 由测试套件通过 `ooxmlsdk` 执行，不是每次生产编译的运行时步骤。

完整 Word/OOXML 功能地图与长尾标准来源见 [`docs/word-ooxml-research.md`](docs/word-ooxml-research.md)。

## 架构导航

| 路径 | 职责 |
|---|---|
| `src/syntax/` | mode-aware lexer、lossless rowan CST、typed syntax facade |
| `src/frontend/` | 参数 schema、callable catalog、typed expression plan、有限展开 |
| `src/core/` | 消除模板运行时后的 typed 文档语义与 source provenance |
| `src/hir/` | 文档 intent、typed catalog、story/flow 结构 |
| `src/mir/` | Word 语义正规化、表格 occupancy、单位和布局 plan |
| `src/lower/` | MIR 到 schema-ready LIR/package plan |
| `src/lir/` | OOXML-ready part、relationship、paragraph/run/table/section 模型 |
| `src/emit/` | quick-xml + zip 的 schema-order 序列化 |
| `src/compiler/` | 公开编译与检查入口及阶段编排 |
| `src/diagnostic/` | 稳定错误码、消息、source span 与机器可读 JSON 诊断报告 |
| `src/format/` | 无损 CST 格式化器（幂等、保留注释/正文、语法错误弹性） |
| `src/lsp/` | 基于 `lsp-server` / `lsp-types` 的 stdio LSP 服务端（诊断、格式化、补全、符号、悬停、跳转） |
| `editors/nvim/` | 官方 Neovim 插件（filetype、双模式 syntax、原生 `lsp/word_dsl.lua`、`:WordDslBuild`/`:WordDslCheck`/`:WordDslFormat`） |
| `src/asset.rs` | 资源加载抽象和根目录约束的文件实现 |
| `src/main.rs` | CLI（`build` / `check` / `fmt` / `lsp`）、原子文件替换、终端与 JSON 诊断 |

实际管线：

```text
SourceFile
  → Parse
  → Frontend::lower
  → CoreLower::lower
  → HirLower::lower
  → MirLower::lower
  → Emitter::emit
```

## 开发与验证

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo check --workspace --all-targets --all-features
```

集成测试覆盖 deterministic bytes、package manifest/relationships/content types、精确 OOXML、`ooxmlsdk` schema validation、稳定 diagnostics、invalid-source no-write 和 CLI 的事务式输出。

新增能力必须保持：

1. Surface 保留作者语义和精确 source span。
2. 参数、expression 与有限控制流在进入 Core 前完成类型检查和展开。
3. Core/HIR/MIR/LIR 使用本层 typed value，不传 property string bag 或 raw QName。
4. MIR 正规化 Word 语义；emitter 不修复或重解释业务值。
5. LIR 只接收 schema-ready 值；emitter 按 OOXML 内容模型顺序输出。
6. 新能力证明 deterministic bytes、invalid no-write 和 schema-valid DOCX。
7. 未知输入不静默丢字段、改值或产生 fallback markup。

## 深入阅读

| 文档 | 内容 |
|---|---|
| [`docs/dsl-language-design.md`](docs/dsl-language-design.md) | 语言语法、语义、语用、终止模型、诊断与版本切片 |
| [`docs/dsl-ir-architecture.md`](docs/dsl-ir-architecture.md) | Surface/Core/HIR/MIR/LIR 分层与跨层不变量 |
| [`docs/ir-model-design.md`](docs/ir-model-design.md) | 具体 IR、typed catalog、story、range、field、package 抽象 |
| [`docs/word-ooxml-research.md`](docs/word-ooxml-research.md) | Word 功能矩阵、OOXML parts/schema、扩展与兼容长尾 |
| [`docs/rust-coding-guidelines.md`](docs/rust-coding-guidelines.md) | 本仓库 Rust 编码规范 |

## 当前结论

`word-dsl` 已贯通“高层 DSL → typed data/control flow → semantic document → story-aware/Word-normalized IR → schema-ready OOXML → deterministic DOCX”的主路径。它现阶段最有价值的定位是：**一个边界明确、错误可定位、输出可复现的 Word 文档生成编译器**。
