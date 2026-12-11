# Word DSL 语言设计（语言基线）

> 状态：语言基线；语义、终止模型与诊断模型已收敛；Surface 已完成两模式 `--- ... ---` Code preamble + `@` Markup 触发 + `.variant` + `{}` record 语法重设计，后端覆盖至 v0.30 东亚排版、文档网格与文本框视觉原语（`settings { ... }` 文档排版/兼容设置与 `w:docDefaults` 语言、`@section` `doc_grid`、段落行单位 `before_lines`/`after_lines`、行内 `fit_width` `<w:fitText>`、以及 `@textbox` `text_direction`/`vertical_alignment`/`fill`/`border`）、v0.29 学术/正式文档版式以及 v0.28 格式化器与 stdio LSP 工具链
> 上层架构：[Word DSL / IR 分层架构设计](./dsl-ir-architecture.md)  
> 具体 IR：[Word DSL 具体 IR 与 OOXML 抽象设计](./ir-model-design.md)  
> 格式研究：[Word 与 OOXML 研究文档](./word-ooxml-research.md)
> Rust 规范：[Rust 编码规范](./rust-coding-guidelines.md)

## 阅读约定

本文区分三类陈述：

- **【事实】**：来自语言规范、官方文档或项目一手资料，末尾标 `[源N]`。
- **【决策】**：本项目采用的语言或实现选择。
- **【推断】**：从事实推导出的工程判断，不伪装成外部规范结论。

本文中的 `Surface` 是作者书写的语言，`Core` 是语法糖展开后的前端内部语言，HIR/MIR/LIR 沿用上层架构定义。本文只设计 DSL 与前端边界，不重定义 Word、OOXML 或 IR。

---

## 1. 结论先行

### 1.1 语言定位

【决策】采用 **markup-first、静态类型、纯求值、非图灵完备** 的混合 DSL：

```text
DSL Source
  -> lossless CST
  -> Surface AST
  -> desugar
  -> Core AST
  -> resolve + typecheck
  -> budgeted evaluate
  -> HIR DocumentIntent
```

源文件采用清晰的两模式设计：可选的顶部 `--- ... ---` Code preamble 放置所有声明（`params`、`enum`、`metadata`、`settings`、`theme`、`style`、`numbering`、`data_store`、`let`、`fn`、`component`），无需指令前缀；正文为 Markup 模式，直接书写自然正文、Markdown 标题与多级列表，并用单个 `@` 统一触发块级/行内构造器、控制流、Word 域与插值（简洁 `@expr` 与任意复杂 `@{ expr }`）。所有内建枚举选项统一使用 `.variant`（用户 `enum` 同时支持上下文推导 `.variant` 与限定名 `Enum.variant`），所有 record 统一使用 `{ key: value }`。

示意：

```text
---
params {
  customer: string,
  show_appendix: bool = false,
}
---

@section(page: { size: .a4, margin: 25mm }) {
  # @params.customer 季度报告

  @if params.show_appendix {
    ## 附录
    @word.toc(levels: 1..=2, include_page_numbers: true, hyperlinks: true)
  }
}
```

### 1.2 核心决策

1. **不需要图灵完备**：文档生成需要有限数据上的选择、变换和展开，不需要无界计算。
2. **允许不可变绑定、`if`、穷尽 `match`、有限 `for`、comprehension、非递归函数与组件**。
3. **禁止递归、`while`、可变状态、异常、动态导入、反射、网络、时钟、环境变量和任意宿主函数**。
4. **静态终止不等于资源廉价**：另设 step、展开节点、文本、集合、导入、调用和 XML/资产预算。
5. **函数与组件分开**：`fn` 只返回数据；`component` 返回 `inline` 或 `blocks`，避免内容构造与普通计算混成一套动态调用模型。
6. **Word 动态语义是数据，不是 DSL 控制流**：PAGE、TOC、REF、MERGEFIELD、SDT binding 只构造 HIR 意图，生成时不执行。
7. **formatter 是 v1 必需品；LSP 长期必需但分阶段；独立 linter 优先级低于编译器诊断**。
8. **编译器诊断采用 rustc 式结构**：稳定错误码、主/次 span、上下文、note、help、可应用修复和机器可读输出。
9. **Rust 前端推荐手写事件式 lexer/parser + `rowan`**；不把 parser combinator 的 AST 当 lossless CST。
10. **IR 推荐普通 Rust 代数数据类型 + append-only typed arena**；图算法和有序映射用小型辅助库，不引入通用“IR 框架”。
11. **DOCX 核心 emitter 推荐 `quick-xml` + `zip`**；高层 DOCX crate 不作为第二套文档模型。`ooxmlsdk` 适合作为 Transitional 参考实现、差分验证器和未来可评估后端。

### 1.3 非目标

本文不负责：

- 定义 Word 全功能和 OOXML 标签边界；见格式研究文档。
- 重复定义 HIR/MIR/LIR；见架构与 IR 文档。
- 实现 parser、formatter、LSP 或 DOCX emitter。
- 承诺 Word 在不同版本、字体、打印机和平台上的分页一致。
- 在 v1 开放用户宏、任意宿主扩展或 round-trip 编辑语法。

---

## 2. 语言模型研究与计算能力

### 2.1 参照语言

#### Typst：文档构造与脚本融合

【事实】Typst 提供 markup/code 模式、内容值、函数、`let`、`if`、`for`、`while`、可变赋值以及函数返回内容 [源5]。

【推断】`while` 与可变状态足以让用户写出不终止程序，因此 Typst 不提供本项目所需的全局终止保证。本文吸收“内容是一等构造结果”和紧凑文档组件，但拒绝无界循环与变异。本文不凭 `while` 单独宣称 Typst 的形式化图灵完备性。

#### Starlark：最接近的控制模型

【事实】Starlark 规范明确写明 execution is finite，不允许递归或无界循环；循环遍历有限 iterable；同一输入和解释器得到相同结果；默认不能访问环境；函数递归调用是动态错误。规范据此明确判断 Starlark 非图灵完备 [源1]。

【事实】Starlark 同时提醒：保证终止不等于限制时间和空间，宿主仍应限制执行步数 [源1]。

【决策】本文采用有限迭代、静态名字、字面量导入、无环调用和运行时预算；进一步禁止重赋值，并把递归检查提前到静态阶段。

#### CEL：成本与宿主边界

【事实】CEL 官方资料称其 mutation-free、not Turing-complete、terminating，并提供成本估算；CEL 没有用户定义函数，迭代由对既有集合的宏完成 [源2]。

【决策】本文采用“有限集合上的迭代”和预算意识，但保留非递归数据函数与文档组件；否则报告模板会把所有复用逻辑推回宿主。

#### Dhall：总语言

【事实】Dhall 官方声明其非图灵完备且求值总会终止；语言没有用户定义递归类型、递归值或递归函数 [源3]。

【决策】本文不采用 Dhall 的类型级强规范化体系。Word DSL 的作者更需要直接、可解释的静态禁例：无递归调用图、无无界循环、只遍历有限值。

#### CUE：配置与计算分离

【事实】CUE 维护者明确说明不允许通用递归，意图保持 Turing incomplete，并把“计算与配置严格分离”列为核心原则 [源4]。

【决策】复杂算法留给宿主预处理；DSL 负责有限数据到文档意图的纯展开。

#### Jinja、Mustache、Nix：边界反例

- 【事实】Jinja 支持宏、导入、继承和 recursive loop [源6]。递归能力意味着不能仅凭模板语法给出全局终止保证；本文因此禁止用户递归。
- 【事实】Mustache 的 section 与 inverted section 能表达 truthiness 条件和列表迭代，但不提供任意表达式与赋值 [源7]。它适合简单替换，不足以承载类型化 Word 构造、样式、域、数据 schema 和诊断。
- 【事实】Nix 是纯函数式语言，同时支持递归定义 [源8]。纯度本身不保证终止；终止模型必须单独设计。

### 2.2 比较表

| 语言 | 文档/配置定位 | 全局终止保证 | 迭代 | 用户递归 | 可变状态 | 本项目吸收点 |
|---|---|---:|---|---:|---:|---|
| Typst | 文档排版 | 否 | `for`、`while` | 允许函数递归 | 允许 | 内容值、组件、markup-first |
| Starlark | 配置 | 是 | 有限 `for`、comprehension | 禁止 | 局部允许 | 主要控制模型 |
| CEL | 表达式 | 是 | 有限集合宏 | 无 | 无 | 成本模型、纯宿主边界 |
| Dhall | 配置 | 是 | fold/内建归约 | 无通用递归 | 无 | 总语言原则 |
| CUE | 约束配置 | 受限计算 | comprehension | 无通用递归 | 无 | 计算与配置分离 |
| Jinja | 模板 | 否 | `for`、recursive loop | 允许 | 有限 | 递归禁例 |
| Mustache | logic-less 模板 | 实现与 partial 图相关 | section 列表迭代 | 无函数系统 | 无 | 表达力下限 |
| Nix | 配置/构建 | 否 | 函数与递归结构 | 允许 | 纯值 | 纯度不等于终止 |
| 本文 Word DSL | 文档生成 | **是** | 有限 `for`、comprehension | **静态禁止** | **禁止** | 可诊断、确定、受预算 |

### 2.3 为什么 Word DSL 不需要图灵完备

【决策】不需要，理由如下：

1. 合法输入是有限的 params、数据文件、资产和模块图，合法输出是有限 DOCX 包。
2. 报告常见计算是过滤、映射、分组、聚合、条件选择和重复构造；这些都能在有限集合上表达。
3. 任意深树可由宿主先扁平化，或由审计过的 `tree.flatten` 内建转为有限列表，不需要用户递归。
4. Word 页码、目录、交叉引用和邮件合并不是生成器要计算的通用程序，而是要持久化的 Word 指令。
5. 允许无界计算会直接损害嵌入式库、LSP 预览、CI 和服务端生成的可用性。

### 2.4 终止模型

【决策】所有合法程序满足：对任意合法且有限的输入环境，求值终止。

静态规则：

- **R1 有限值**：字面量、记录、列表、数据表和 XML 数据必须有限；宿主输入拒绝循环对象图。
- **R2 有限迭代**：`for` 和 comprehension 只接受 `list<T>`、`dict<K,V>`、`range`、`data_table<T>`；不开放可增长 iterator 和直接 string 迭代。
- **R3 无环调用**：`fn` 与 `component` 不是一等值；直接调用目标静态已知；跨模块调用图必须为 DAG。
- **R4 无环类型**：type alias 不可直接或间接递归。
- **R5 无动态代码**：没有 eval、反射、动态 import、动态成员调用、用户宏或宿主任意函数。

由 R1–R5：循环次数由既有有限值决定，调用深度由 DAG 高度封顶，因此每个合法程序终止。Meyer 与 Ritchie 对有界 LOOP 程序的研究说明，有限循环仍可表达丰富的原始递归计算 [源9]。本文只据此支持“有界循环具有足够表达力”；**不声称固定程序一定具有多项式时间上界**。

### 2.5 资源预算

静态终止不能防止巨大有限计算。v1 必须在 `GenerateOptions` 中提供下列预算；达到上限产生确定性错误，不 panic、不静默截断：

| 预算 | 建议默认值 | 计数点 |
|---|---:|---|
| parser token | 2,000,000 | lexer 每产生一个 token |
| 语法嵌套深度 | 256 | 括号、记录、内容块、控制块 |
| import 文件数 | 128 | 每个唯一规范化模块路径 |
| import 深度 | 32 | 模块 DAG 最长路径 |
| 求值 step | 10,000,000 | 表达式、调用、循环迭代、构造器 |
| 调用深度 | 128 | `fn` 与 `component` 调用 |
| 单集合元素 | 1,000,000 | list、dict、comprehension、flatten |
| 展开 HIR 节点 | 1,000,000 | 每个生成的 block/inline/definition |
| 生成文本 UTF-8 字节 | 64 MiB | 文本拼接和插值 |
| custom XML 字节 | 16 MiB | 解析后的 customXml 数据 |
| 单资产字节 | 64 MiB | 图片、嵌入对象、模板资源 |
| 总资产字节 | 512 MiB | 包内二进制资源总量 |

`0` 不表示 unlimited。无限预算必须是宿主 API 中显式的 `Limit::Unlimited`，服务端 profile 禁止选择它。

### 2.6 确定性

【决策】相同输入集和相同编译器版本必须产生字节相同的 DOCX。输入集包括：源文件、模块、数据文件、资产、params、target profile、fallback policy、预算和显式 seed。

- `int` 是 checked i64；溢出报错。
- `decimal` 是十进制定点：有符号 i128 coefficient，scale 为 0–28；超范围报错；没有 binary float。
- decimal 的 `+`、`-`、`*` 必须精确可表示；`/` 只接受精确有限结果。需要舍入时调用 `decimal.divide(value, by:, scale:, rounding:)`。
- `length` 以精确有理数和单位表示，进入 MIR 后统一到 typed Word units。
- list、record、dict 保持定义/插入顺序；稳定 sort 必须有确定比较键。
- string 的 `len` 计算 Unicode scalar value 数；v1 不开放 string 下标、切片或直接迭代。
- 没有隐式 locale。日期、金额、百分比通过 `format` 命名空间显式提供 locale、rounding 和 pattern。
- ZIP part 顺序、关系 ID、部件名、XML namespace 前缀、属性顺序、时间戳和压缩选项全部由 emitter 固定。
- Word 打开后更新的域和分页不属于字节确定性承诺。

---

## 3. Surface 语言

### 3.1 两模式与 `@` 单一触发规则

【决策】以文件首部可选的 `--- ... ---` 栅栏区分 **Code preamble** 与 **Markup body**，在 Markup 中使用 `@` 作为唯一指令/插值触发符：

- **Code preamble（可选，位于文件顶部 `---` 与 `---` 之间）**：纯代码模式，声明 `params`、`metadata`、`settings`、`theme`、`enum`、`style`、`numbering`、`data_store`、`let`、`fn`、`component`，不带 `@` 前缀。
- **Markup body（闭合 `---` 之后，或省略 preamble 时的整份源码）**：默认按正文解析：
  - `# ` 至 `###### ` 是 Markdown 标题；`- ` 与 `1. ` 支持按缩进嵌套的多级列表项。
  - `@section`、`@header`、`@footer`、`@document`、`@p`、`@heading`、`@list`、`@item`、`@table`、`@thead`、`@row`、`@cell`、`@image`、`@textbox`、`@page_break`、`@column_break`、`@word.toc`、`@sdt.<kind>`、`@if`、`@else`、`@for`、`@match` 以及 `@component(...)` 均由 `@` 触发。
  - 行内构造器（`@span`、`@br`、`@tab`、`@page_break`、`@column_break`、`@link`、`@bookmark`、`@comment`、`@ins`、`@del`、`@footnote`、`@endnote`、`@sdt.<kind>`、`@word.page()`、`@word.pages()`、`@word.ref(...)`、`@word.page_ref(...)`）和插值（`@name`、`@a.b`、`@fn(...)`、`@{ expr }`）在所有普通正文、标题、列表项、单元格与 `@p[...]` 中统一可用。
  - 邮箱地址中紧跟在 ASCII 字母数字后的 `@`（如 `alice@example.com`）保持为普通文本；中文与 `@` 插值紧邻时自动断词（如 `第@word.page()页`）。
  - 行首 `\` 取消一次行级标记识别；行内 `\@`、`\[`、`\]`、`\*`、`\_`、`\^`、`\~`、`\\` 转义单个标记字符；`[...]` 行内内容允许平衡嵌套的字面量方括号。
- **统一的 `.variant` 与 `{ ... }`**：所有内建枚举选项强制使用 `.variant`（如 `.a4`、`.center`、`.fixed`、`.single`、`.auto`、`.小四`）；用户 `enum` 同时支持按预期类型推导的 `.variant` 与限定名 `Enum.variant`。所有 record 一律使用 `{ key: value }`，`(...)` 只用于表达式分组与参数列表。

例：

```text
@p[这是显式段落，支持图 [1] 与邮箱 alice@example.com。]

\@p [这一整行作为普通文字输出。]

for sale in 2026 is ordinary prose because Markup directives always start with `@`.
```

### 3.2 编码、标识符和名称

- 源文件必须是 UTF-8；接受 LF 与 CRLF；CST 保留原行尾种类。
- 标识符使用 Unicode `XID_Start` 和 `XID_Continue`，额外允许 `_`；不允许 `-`，避免与减法冲突 [源19]。
- lexer 保留原 spelling；resolver 按 NFC 规范化后比较名称。两个 spelling 规范化到同一名称时报告重复绑定 [源19]。
- 值、函数、组件、样式和属性推荐 `snake_case`；类型与 enum 推荐 `PascalCase`。这是 linter 规则，不是 lexer 限制。
- `_name` 是模块私有名；只有模块别名能跨文件访问公开成员。
- 关键字不能作为裸标识符；v1 不提供 quoted identifier。
- `_` 单独出现只表示 pattern wildcard，不能作为声明名、参数名或字段名。

### 3.3 注释和空白

- `//` 在代码行和独立行开始注释；prose 中间的 `//` 是正文。
- `///` 是导出声明的文档注释，供 hover 和生成的 API 文档使用。
- lexer 对 `///` 采用高于 `//` 的最长匹配；文档注释保留在 lossless CST，并附着到其后的声明。
- v1 不支持块注释。
- 空行终止隐式段落。
- 同一隐式段落内的单换行折叠为一个空格；硬换行必须写 `{{ line_break() }}`。
- formatter 不自动重排 prose，因此不会擅自在中文文本中增加换行。

#### 当前行内格式语法糖

当前可执行子集在 prose、显式 `paragraph [...]`、heading 和 list item 的 inline sequence 中统一识别以下成对定界符：

| Surface | 含义 |
|---|---|
| `**text**` | 粗体 |
| `*text*` | 斜体 |
| `__text__` | 单下划线 |
| `^text^` | 上标 |
| `~text~` | 下标 |
| `~~text~~` | 单删除线 |

- `__` 专用于下划线；单个 `_` 保持正文，避免与标识符和普通下划线文本冲突。
- `~` 与 `~~` 采用最长定界符匹配，分别表示下标和删除线；`^` 表示上标。
- 定界符可正确嵌套并组合 run properties，例如 `**bold __underlined__**`；定界符必须按栈顺序闭合，不允许交叉。
- 开始定界符后和结束定界符前不能是空白。未成对、空内容或不受支持宽度的定界符按原文保留，不静默吞字。
- 这些节点在 Surface desugar 阶段成为 typed inline formatting intent；Core/HIR/MIR/LIR 不保存定界符文本，emitter 分别生成 `w:b`、`w:i`、`w:u w:val="single"`、`w:vertAlign` 和 `w:strike`。

### 3.4 字面量

| 类型 | 例子 | 规则 |
|---|---|---|
| bool | `true`、`false` | 不与数字互转 |
| none | `none` | 只属于 `option<T>` |
| int | `42`、`0x2A`、`-7` | checked i64；负号是一元运算 |
| decimal | `120.50`、`1.25e3` | 十进制定点；无 f64 |
| string | `"text"`、`'text'` | 支持标准转义和 `\u{1F642}` |
| multiline string | 三引号字符串 | 内容保留换行 |
| raw string | `r"C:\path"` | 不解释反斜线 |
| length | `12pt`、`25mm`、`2.5cm`、`1in`、`50%` | typed length/percent |
| color | `#1F4E79`、`#1F4E79CC` | 只在 expression 上下文识别 |
| date | `date(2026, 8, 25)` | 不读取系统时钟 |
| datetime | `datetime("2026-08-25T09:30:00Z")` | 必须含 offset |
| UUID | `uuid"B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B"` | 编译期校验 |
| range | `1..5`、`1..=5` | 前者半开，后者闭区间 |
| dot variant | `.auto`、`.a4`、`.center`、`.approved` | 内建枚举选项，或按上下文预期类型推导的用户 enum variant |
| record | `{ name: "A", active: true }` | 有序具名字段；与分组/调用 `(...)` 严格区分 |

### 3.5 顶层声明（Code Preamble）

```text
---
params {
  quarter: int,
  customer: string,
  show_appendix: bool = false,
}

metadata {
  title: "季度销售报告"
  author: ["销售部", "财务部"]
  language: "zh-CN"
}

theme {
  primary: #1F4E79
  fonts: { major: "Aptos Display", minor: "Source Han Sans SC" }
}

enum Trend { up, flat, down }

let threshold = 1000.00
---
```

规则：

1. import 必须位于所有非 import item 之前。
2. 每个 import 只有 `import "literal" as alias` 一种形式；无全量注入和选择性导入。
3. params 只在主模块声明；通过 `params.name` 访问，不把参数注入全局命名空间。
4. 模块只包含声明；可复用正文必须由 component 导出。
5. 模块图、type alias 图和调用图都必须无环。
6. 路径由 host resolver 规范化；无 glob、网络、环境变量和当前工作目录隐式搜索。
7. 数据 loader 是静态 dependency declaration。宿主在纯 evaluator 运行前读取并校验文件；evaluator 本身不执行 I/O。

### 3.6 样式、主题和 metadata

```text
---
style heading_1: paragraph {
  based_on: word.styles.normal
  font: {
    family: theme.fonts.major,
    size: 18pt,
    bold: true,
  }
  color: theme.primary
  spacing: { before: 12pt, after: 6pt }
  keep_with_next: true
}

style code_char: character {
  family: "Cascadia Mono"
  size: 10pt
}
---
```

- style 是持久化 Word StyleCatalog 条目，不是临时 CSS rule。
- `based_on`、`next`、`link` 和使用处必须是 `style_ref`，不能用任意字符串。
- `word.styles.normal` 等 prelude 名称映射稳定内建 StyleId，不依赖本地化显示名。
- 主题槽保持符号引用到 HIR/MIR；不得在 DSL 求值时提前替换为 RGB 或字体名。
- 属性使用 schema，不接受 string bag；属性对目标节点无效时报类型诊断。
- metadata 值可以引用 params，但不可引用文档动态域。

当前 v0.17 formatting 垂直切片把样式、字符格式和段落格式提升为共享的 typed schema：

- 顶层可有零或一个 `theme`。当前 schema 仍只接受 `primary: #RRGGBB` 与 `fonts: (major: "...", minor: "...")`；字体名必须非空。
- `style <name>: paragraph { ... }` 与 `style <name>: character { ... }` 都创建持久化 Word style。同名 paragraph/character style 可并存，因为两类 ID 空间独立；同 kind 重名仍是 `DuplicateStyle`。paragraph style 接受 `based_on`、`font`、`color` 和下面列出的完整 paragraph format；character style 当前只接受 `font`/`color`。`based_on` 仍只开放 `word.styles.normal`，自定义继承、`next`、`link` 和 effective-properties cache 尚未开放。
- `font.family` 可写单一 literal/theme family，也可写 `(ascii:, high_ansi:, east_asia:, complex_script:)` 的任意非空子集；每个槽位独立保持 literal 或 `theme.fonts.major|minor` 意图，最终映射为 `w:ascii|hAnsi|eastAsia|cs` 或对应 theme attribute。字体名必须为 1..=31 个 Unicode scalar。
- `font.size` 接受可精确表示为 half-point 的 `1pt..=1638.5pt`，以及中文字号：`初号/小初/一号/小一/二号/小二/三号/小三/四号/小四/五号/小五/六号/小六/七号/八号`，分别等于 `42/36/26/24/22/18/16/15/14/12/10.5/9/7.5/6.5/5.5/5pt`。
- 字符量纲字段为：`scale: 1%..=600%`（整数百分比，`w:w`）、`spacing: <signed pt>`（精确 twips，`w:spacing`）、`position: <signed pt>`（精确 half-point，`w:position`）、`kerning: <nonnegative pt>`（精确 half-point，`w:kern`）。超出 OOXML simple-type 值域或不能精确换算时在 emission 前诊断。
- 字符布尔/枚举字段为 `bold`、`italic`、`underline`、`underline_color`、`baseline`、`strikethrough`、`double_strikethrough`、`all_caps`、`small_caps`、`outline`、`shadow`、`emboss`、`imprint`、`hidden`、`highlight`、`emphasis_mark`。显式 `false` 写 `w:val="0"`；underline color 与 style 合并到同一个 `w:u`。single/double strike、emboss/imprint、非零 position 与 superscript/subscript 的冲突显式报错。
- `span(style?: styles.<name>, font?: (...), color?: ...) [non-empty inline]` 至少需要一个格式参数。`style` 使用 typed `CharacterStyleId`；`font`/`color` 复用完整 character-style schema，但作为 run direct properties，不创建匿名 Word style。paragraph style 用在 span、character style 用在 paragraph 都返回 `WrongStyleKind`；未知名称、空内容、缺失全部格式参数、重复/未知参数在写包前失败。span 两端是 run-merge barrier；嵌套 style 由最内层显式 style 覆盖，direct properties 逐字段继承且最内层显式值胜出。direct properties 在 Word 级联中覆盖 `w:rStyle`，`**`/`*` 等 sugar 进入同一覆盖模型。
- theme/font/color 引用跨 Core/HIR/MIR 保持符号意图，直到 LIR/OOXML 才映射。自定义样式按各自声明顺序获得稳定 `DslParagraph<N>`/`DslCharacter<N>` ID；`DefaultParagraphFont` 作为 character style 基类。
- 仅在需要时生成 `word/theme/theme1.xml` 与 `word/styles.xml` 并闭合 content type/relationship。重复属性、未知属性、非法值、缺失 theme、未知/错误 kind style reference 都产生稳定诊断，错误输入不写任何 DOCX 字节。

当前 v0.17 direct paragraph-formatting 垂直切片把显式段落及 paragraph style 的共享格式参数定义为：

```text
paragraph(
  style: styles.body,
  alignment: distributed,
  direction: rtl,
  text_direction: vertical,
  outline_level: 2,
  indentation: (
    start: 24pt,
    end_chars: 1.5,
    first_line_chars: 2,
  ),
  spacing: (before: 6pt, after: 9pt, line: (multiple: 1.5)),
  keep_with_next: false,
  keep_together: true,
  widow_control: false,
  page_break_before: true,
  snap_to_grid: true,
  line_numbering: include,
  hyphenation: auto,
  auto_space_latin_asian: true,
  auto_space_asian_numbers: true,
  kinsoku: true,
  overflow_punctuation: true,
  top_line_punctuation: true,
  word_wrap: true,
  adjust_right_indent: true,
  contextual_spacing: true,
  text_alignment: baseline,
  borders: (bottom: (style: single, size: 0.5pt, space: 1pt, color: #1F4E79)),
  shading: (fill: #FFFF00, color: auto, pattern: percent_10),
  tabs: [(position: 2in, alignment: center, leader: dot)],
) [正文]
```

- `alignment` 接受 `left|center|right|justified|distributed`；`direction` 接受 `ltr|rtl` 并控制双向阅读顺序；`text_direction` 接受 `horizontal|vertical|bottom_to_top|horizontal_rotated|vertical_rotated|vertical_left_to_right_rotated`，分别映射 OOXML 的六个标准文字流方向。`outline_level` 接受 `body|1..9`。直接格式与 style 可同时出现，显式 `false` 不能因值为假而丢弃。
- `indentation` 的 `start|end|first_line|hanging` 接受可表示为 twips 的非负 `pt|mm|cm|in`；对应 `*_chars` 接受精确到 0.01 字符的非负 decimal，序列化值为字符数乘 100。一个轴不能同时指定物理长度和字符单位，所有 first-line 形式与所有 hanging 形式互斥。
- `spacing.before|after` 接受非负绝对长度；`line` 必须恰有 `(multiple: <正数>)`、`(exact: <正长度>)` 或 `(at_least: <正长度>)` 之一。multiple 使用 Word 每行 240 单位并确定性四舍五入。
- `keep_with_next`、`keep_together`、`widow_control`、`page_break_before`、`snap_to_grid`、`auto_space_latin_asian`、`auto_space_asian_numbers`、`kinsoku`、`overflow_punctuation`、`top_line_punctuation`、`word_wrap`、`adjust_right_indent`、`contextual_spacing` 都保持省略/开/关三态；`line_numbering` 为 `include|suppress`，`hyphenation` 为 `auto|none`，`text_alignment` 为 `auto|top|center|baseline|bottom`。
- `borders` 支持 `top|left|bottom|right|between|bar`；每边 size 为 `0.25pt..=12pt` 且精确到 1/8pt，space 为整数 `0pt..=31pt`，color 为 `auto|#RRGGBB`。style 覆盖全部非 art 的标准 `ST_Border` 线型：基础 `none|single|thick|double|dotted|dashed|wave`，复合 `dot_dash|dot_dot_dash|triple|thin_thick_small_gap|thick_thin_small_gap|thin_thick_thin_small_gap|thin_thick_medium_gap|thick_thin_medium_gap|thin_thick_thin_medium_gap|thin_thick_large_gap|thick_thin_large_gap|thin_thick_thin_large_gap|double_wave|dash_small_gap|dash_dot_stroked|three_d_emboss|three_d_engrave|outset|inset`。`shading` 要求 pattern `clear|solid|percent_5|percent_10|percent_20|percent_25|percent_50|percent_75`，fill/color 可选。
- `tabs.position` 必填；alignment 为 `start|center|end|decimal|bar|clear`，leader 为 `none|dot|hyphen|underscore|heavy|middle_dot`。位置按 twips 升序规范化，同物理位置重复时报错。
- Core/HIR 保留 typed 单位、枚举和三态意图；MIR 才换算 twips、字符百分之一、half-points 与 line-spacing；LIR emitter 严格按 `CT_PPr`/`CT_RPr` schema order 序列化。不含直接格式时不生成空 `w:pPr`。
- 缺失、重复、unsupported、值形状和值域错误都在 emission 前返回字段专用稳定诊断，且抑制由同一根因引发的级联诊断。

当前 v0.5 metadata 垂直切片采用严格窄面：

- 文件可在正文前声明零个或一个 `metadata { ... }`；重复声明是编译错误。没有 metadata 时不生成任何属性 part，现有 DOCX 字节保持不变。
- `title` 只接受单个字符串；`author` 只接受非空字符串列表；`language` 只接受语法良好的 BCP 47 language tag 字符串。空标题、空作者项、空作者列表、非法 language tag、重复属性和未知属性都在 emission 前诊断。
- 三个字段保持 typed 值和 source provenance，经 HIR `Metadata`、MIR `CorePropertiesPlan`、LIR `CoreProperties` 降级；作者按输入顺序稳定序列化为单个 `dc:creator` 值。
- 有 metadata 时按需生成 `docProps/core.xml`、package-root core-properties relationship 与 content-type override；当前不生成 extended/custom properties，也不伪造 created/modified/revision 等动态字段。
- 本切片尚未开放 params 引用；上面的“可以引用 params”是完整语言目标，不是当前可执行子集。

### 3.7 数据与 custom XML

生成时数据：

```text
data thresholds = json("data/thresholds.json")

data offices = [
  (name: "Shanghai", active: true),
  (name: "Singapore", active: true),
]
```

Word custom XML（当前 v0.18 可执行语法）：

```text
data_store project {
  item_id: "{B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B}"
  xml: "<project><customer>Acme</customer></project>"
  schemas: ["urn:example:project"]
}
```

边界：

- params/data 可参与 DSL 的 `if`、`for` 和函数计算。
- data_store 在生成时解析并持久化，但不能反向作为 DSL 控制流输入；SDT 可在 Word 中绑定它。
- v0.18 的 `item_id` 和 `xml` 使用字符串字面量；`item_id` 必须是唯一 UUID 并规范化为大写花括号形式。
- XML 必须有且仅有一个根元素；拒绝 DTD、entity declaration、external entity、URI resolution 和非 UTF-8 声明。已有 XML declaration 原样保留，没有 declaration 时 emitter 补入 UTF-8 declaration。
- `schemas` 是可选的 namespace URI 字符串列表，保持源码顺序写入 item properties；store 名和 item ID 分别在各自命名空间唯一。
- `xml"""..."""`、安全结构化插值和动态 XML 构造仍是后续语法；v0.18 不把普通字符串中的模板文本当作插值执行。
- OOXML 片段不允许放进安全 custom XML literal；OOXML raw 只存在于 unsafe 边界。

### 3.8 表达式、绑定和类型

表达式支持：

- 字面量、list、record、成员访问、list/dict 下标。
- 函数调用和审计过的 builtin。
- checked 算术、比较、`&&`、`||`、`!`、`in`、`not in`。
- `if` 表达式、穷尽 `match` 表达式。
- `a ?? default` 和 `a?.field` option sugar。
- list comprehension。
- range。

```text
let active = [office for office in offices if office.active]
let total = sum([row.amount for row in sales.rows])
let label_text = if len(active) == 1 { "office" } else { "offices" }
```

规则：

- 所有绑定不可变；没有赋值、`append` 或 alias mutation。
- 同一作用域重复绑定是错误；嵌套 shadowing 允许但默认 lint。
- 无隐式数值、string、bool 和 option 转换。
- `+` 只接受相同数值类型或 string；不把任意值自动 stringify。
- `none` 不能直接插值；必须 `??` 或 match。
- bool/int/decimal/date/length 的文本格式是 locale-neutral canonical form；面向读者的格式必须调用 `format`。
- dict 迭代键；键值对使用 `.items`，顺序为插入顺序。

#### v0.20 参数与有限展开基线

v0.20 在 v0.19 纯前端之上加入递归集合值、结构化 record 和有限 block `for`，且不把运行期语言泄漏到文档 IR：

```text
params {
  lines: list<{
    description: string,
    quantity: int,
    amount: decimal,
  }>
}

let marks = ["net", "gross"]

document {
  for line in params.lines {
    if line.quantity > 0 {
      paragraph [{{ line.description }} × {{ line.quantity }} = {{ line.amount }}]
    }
  }
}
```

- 当前参数类型以 `string`、`bool`、checked `i64` `int`、exact `decimal` 和 nominal enum 为叶子，并递归组合 `list<T>`、单层 `option<T>` 与结构 record `{ field: T, ... }`。字段必须显式标注类型；list 同质；record 字段名唯一。default 可以使用同类型的常量与 enum variant；不能引用 `params` 或 `let`。
- decimal 使用 `i128` coefficient 与最多 38 位规范化 scale，不经过 `f64`。JSON object/array 递归解码为 exact host value；根仍必须是 object。v0.23 起 JSON `null` 只属于 option；每一层重复 key 都保留到诊断，record 的缺失、未知、重复字段和叶子类型错误报告完整路径，例如 `lines[2].amount`。
- 宿主通过 library `InputValues` 或 CLI `--params <JSON file>` 注入不可变值。enum 参数接收裸 variant string；record 在校验后按声明字段顺序规范化，因此仅改变 JSON object 字段顺序不会改变 DOCX bytes。
- 当前 evaluator 支持 scalar/list/record/enum/option 字面量与 constructor、`params.name`、record/optional 成员访问、顶层顺序 `let`、expression match、整数 range、括号、一元 `!`/`-`、`+`、`??`、`==`/`!=`、`<`/`<=`/`>`/`>=`、`&&`/`||`。不做数值、字符串或 option 隐式转换；每个表达式最多 512 个求值节点。
- `for name in expression { blocks }` 的 iterable 必须求值为 list。循环保持输入顺序；空 list 产生零个 block；循环体可嵌套 `if`/`match`/`for`；局部绑定词法作用域化，内层同名 binding 临时 shadow 外层并在退出时恢复。当前不支持解构、`break`、`continue`、mutation 或循环内 `let`。
- Pure Frontend 为每次循环迭代和 component 调用分配内部 `ExpansionId`，并以 `(ExpansionId, SourceSpan)` 记录插值、动态 constructor 值和 `if`/`match`/`for` 所选 block sequence。同一 CST 节点被重复实例化时不会互相覆盖；该身份只存在于前端求值结果，不成为 Core/HIR/MIR/LIR 的公共节点。
- `{{ expression }}` 复用同一个 evaluator，只允许具有 canonical text 的 string/int/decimal/enum/present-option 结果；`none`、bool 和 collection 不可直接插值。既有 `{{ word.* }}` 域调用仍由 field parser 处理，不把 Word 运行期值拉回 DSL 求值。当前动态 constructor 切片仍只覆盖内容控件的 `checked`、`multiline`、`temporary` 与 `allow_insert_delete` bool。
- block `if`/`match`/`for` 都在 typed Core 构造前完成实例化。document、section 正文、header/footer、note/endnote、comment body、textbox 和 block content control 等所有 block story 走同一前端展开路径；Core/HIR/MIR/LIR 不保留 condition、match、loop、binding 或 expression 节点。
- 一个 host collection 最多包含 100,000 个递归 collection item；一次编译的循环/comprehension 迭代总量同受该上限约束；活动 `if`/`match`/`for` 展开深度最多 128 层；展开后的 block 总量最多 50,000。预算耗尽、非 list iterable、nominal type/pattern、成员错误和递归输入 schema 错误都有稳定 diagnostic code 与 source span；任一错误不构造 Core，也不写输出。

#### 当前 v0.21 静态 callable 切片

v0.21 在同一 Pure Frontend seam 加入具名静态 callable；声明、调用、参数绑定、类型检查、调用图检查和实例化均在 typed Core 构造前完成：

```text
fn double(value: int) -> int = value * 2
fn repeat(value: int, other: int = value) -> int = value + other

component badge(label: string) -> inline [**{{ label }}**]

component invoice_line(
  label: string,
  quantity: int,
  price: decimal,
) -> blocks {
  paragraph [{{ badge(label) }} × {{ quantity }} = {{ quantity * price }}]
}

document {
  invoice_line("Consulting", quantity: 3, price: 1250.00)
}
```

- `fn name(parameters) -> type = expression` 定义纯数据函数。当前参数和返回类型复用 `string`、`bool`、checked `i64` `int`、exact `decimal`、`list<T>` 与结构 record；函数体可调用其他 `fn`，但不能生成文档内容。
- `component name(parameters) -> blocks { ... }` 与 `component name(parameters) -> inline [...]` 分别返回 block sequence 和 inline sequence。block component 以独立 block-call 行调用；inline component 在 `{{ component(...) }}` 位置实例化，并保留 strong/span/bookmark 等 typed inline 结构，不先压成字符串。
- 调用同时支持 positional 与 named argument；named argument 后禁止 positional argument。未知、缺失、重复参数均有独立稳定诊断。default 按声明顺序求值，只能引用更早的 callable 参数；caller 显式值在 caller scope 求值。
- 名称与 callable kind 在全文件静态解析。数据位置只能调用 `fn`，block 行只能调用 `blocks` component，直接 inline 插值只能调用 `inline` component；错误 context 不进入 Core。
- function body、default 和调用参数在 Pure Frontend 做结构类型检查；运行期求值仍复查实值类型和函数返回类型，作为编译器不变量的第二道防线。当前没有隐式 int/decimal/string 转换；`int * decimal` 的结果为 exact `decimal`。
- 编译器构建完整 callable graph，直接递归、互递归和跨 function/component 环均在实例化前拒绝。当前 callable 最多 1,024 个，每个最多 64 个参数，调用图最多 10,000 条边；一次编译最多 100,000 次 callable invocation，活动调用深度最多 128。
- component 每次调用分配新的 `ExpansionId`。参数 locals、嵌套 `if`/`for`、inline interpolation、动态 constructor 值及进一步 component 调用均以该实例隔离；同一 component CST 被多次展开不会覆盖前次求值。
- 当前函数调用可出现在函数体、component 参数、插值和控制表达式中；顶层 `let` 仍在 callable catalog 建立前顺序求值，因此 v0.21 不允许 `let` 调用用户函数。方法调用、重载、泛型、variadic、tail-content 参数和 component 一等值仍未实现。

#### 当前 v0.22 typed expression plan 与 list comprehension 切片

v0.22 把 v0.21 分离的静态类型解析器与运行期 token evaluator 合并为一次 lowering、重复执行的 typed expression plan，并开放有限 list comprehension：

```text
fn double(value: int) -> int = value * 2
fn keep(value: bool) -> bool = value

let active = [
  office
  for office in params.offices
  if keep(office.active)
]
let doubled = [double(item) for item in 1..=3]

document {
  for office in active {
    paragraph [{{ office.name }}]
  }
}
```

- `[` *element* `for` *name* `in` *iterable* (`if` *predicate*)? `]` 是 lossless Surface/CST 节点。当前只接受单名绑定；iterable 必须静态为 `list<T>`，predicate 必须为 `bool`，结果为保持输入顺序的 `list<U>`。
- element 与 predicate 共享 comprehension local；该 local 只在两者内可见，内层同名 comprehension/`for`/callable 参数按词法规则 shadow 外层值，退出后恢复。空输入产生空 list，不执行 predicate 或 element。
- 当前可执行 range 为两个非负 `i64` 整数字面量构成的闭区间 `start..=end`；`start > end` 产生空 list。半开 range、动态 bound、step、解构、多个 `for` clause 和异步/惰性 iterator 尚未开放。
- `TypedExprPlan` 统一保存已解析的 literal/name/member、list/record/range、conditional、unary/binary、function call 与 comprehension 节点及其静态 `InputType`/`SourceSpan`。静态 callable 检查与运行期 evaluator 复用同一 lowering，不再维护第二套 token/type 运算语义。
- plan 以表达式 `SourceSpan` 在一次编译内缓存；重复循环和 component 实例只执行 plan。comprehension/range 输出 item、comprehension/`for` 迭代步数与 callable invocation 分别进入同一编译级共享预算，越界在 Core 构造前返回稳定诊断且不写输出；scalar token expression 仍受 512 节点上限约束。
- callable declaration 先建立签名 catalog，顶层 `let` 再按源码顺序求值，因此 v0.22 允许 `let` 调用已声明的非递归 `fn`。全部 binding 类型确定后再统一检查 callable body、参数、context 与 DAG；函数和 component 仍不是一等值。
- 当前实现已推进至 v0.26 的 page/section 标准版式：page/columns 的 typed value 已贯通 Core/HIR/MIR/LIR，MIR 独占 Word twips 正规化，emitter 按 `CT_SectPr` 顺序生成；下一切片是多级 numbering/list。Word 365 扩展继续后置，控制流仍须在 typed Core 构造前完成类型检查和有限展开。

#### 当前 v0.23 `enum`、`option` 与穷尽 `match` 切片

v0.23 已开放无 payload 的 nominal enum、单层 `option<T>` 与 enum/option match，不把 pattern matching 扩成通用动态分派：

```text
enum Trend { up, flat, down }

params {
  trend: Trend
  subtitle: option<string>
}

fn trend_label(value: Trend) -> string =
  match value {
    Trend.up => "增长",
    Trend.flat => "持平",
    Trend.down => "下降",
  }

document {
  match params.subtitle {
    none => {
      paragraph [无副标题]
    }
    value => {
      paragraph [{{ value }}]
    }
  }
}
```

- enum 是 nominal type；variant 只能写作 `Type.variant`。同名 enum、同 enum 内重复 variant、未知 type/variant 均在 Pure Frontend 诊断。v0.23 不支持 payload、generic、开放 enum 或 imported enum。
- host JSON 在已声明 enum 类型的位置用裸 variant string，例如 `"up"`；校验后转成携带 enum identity 的值，不与普通 string 混用。
- `option<T>` 的值为 `none` 或一个 `T`。v0.23 禁止嵌套 option。JSON `null` 仅能进入 option；缺失且无 default 的 option 参数/record field 归一化为 `none`，缺失且有 default 时使用 default，显式 `null` 始终表示 `none`而不触发 default。
- expression match 的 arm 为 `pattern => expression`；block match 的 arm 固定为 `pattern => { blocks }`。enum pattern 为 qualified variant，option pattern 为 `none`、单名 binding 或 `_`；v0.23 不开放 guard、alternation、literal pattern、tuple/record 解构。
- enum match 必须覆盖全部 variant或具有 `_`；option match 必须覆盖 `none` 与 present binding或具有 `_`。重复 pattern、`_` 后 arm 和其他不可达 arm是错误；非穷尽诊断列出缺失 case。
- expression match 的全部 arm 必须产生兼容类型；block arm 产生有限 block sequence。只执行选中的 arm，arm binding 仅在该 arm 内可见，退出后恢复。
- `a ?? b` 要求 `a: option<T>`、`b: T` 并惰性产生 `T`；`a?.field` 要求 `a: option<Record>` 并产生 `option<FieldType>`。当字段本身已是 option 时，`?.` 保持单层 option 而不再嵌套。两者直接进入 typed expression plan，未选中的 `??` 右值不执行。
- enum、option、pattern、match arm、临时 binding、coalesce 与 optional-member 都在 typed Core 前消失；失败不构造 Core且不写 package。

#### 当前 v0.24 动态 table row/cell 切片

v0.24 为数据驱动表格增加专用、lossless 的 table/row/cell body grammar；它不是把任意 block 塞进 table，也不是在 Core 以后运行模板：

```text
params {
  rows: list<{
    name: string,
    quantity: int,
    notes: list<string>,
  }>
}

table(layout: fixed, columns: [2in, 1in]) {
  header(content_control: (kind: rich_text, temporary: true)) {
    cell [Name]
    cell [Quantity]
  }

  for row_data in params.rows {
    row(content_control: (kind: rich_text, temporary: row_data.quantity > 0)) {
      cell {
        paragraph [**{{ row_data.name }}**]
        for note in row_data.notes {
          list(kind: unordered) { item [{{ note }}] }
        }
      }
      if row_data.quantity > 0 {
        cell(content_control: (kind: plain_text)) [{{ row_data.quantity }}]
      } else {
        cell [zero]
      }
    }
  }
}
```

- `table(...) { ... }` body 只接受 `header`、`row`、block `if`、block `match` 和 block `for`；`header`/`row` body 只接受 `cell` 及同三种控制流。两层都复用同一 typed expression/match plan、词法 local、`ExpansionId`、深度和 50,000 expanded-node 预算，嵌套组合不建立第二套 evaluator。
- 一个 table 必须二选一：旧的 `header:`/`rows:` 参数形式，或新的 body 形式；混用是 `InvalidTableArgument` 且不写输出。body 中 header 可省略、最多一个，并且必须在所有实际展开出的 row 之前。
- `cell [inline]` 是单段快捷形式；`cell { blocks }` 保存一个或多个真实 block，因此 paragraph、list、嵌套 table、image、textbox 和 block content control 沿既有 story-aware lowering 路径处理，不先压成 string。空 block cell 仍归一化为一个终止空段落以满足 Word cell 内容模型。
- `cell` 参数为正整数字面量 `row_span`、`column_span` 和可选 `content_control`；`header`/`row` 当前只接受可选 `content_control`。span 仍是结构常量，不接受运行期表达式；内容控件的 `checked`、`multiline`、`temporary`、`allow_insert_delete` 可使用当前实例中的 bool 表达式。
- Pure Frontend 记录 table-item、row-item 和普通 block 三种带 context 的有限展开结果。Surface lowering 消费后只产生既有 `Core Table/TableRow/TableCell`；HIR/MIR/LIR 不新增 condition、match、loop、binding、expression 或 expansion identity。
- 展开后的静态表格继续进入同一 MIR occupancy/width planner：span 放置、纵向 continuation、mixed-width merge、fixed/autofit 与 Word 单位规则没有旁路。扁平 occupancy matrix 在分配前执行 checked `row_count × column_count`，并拒绝超过 1,000,000 slot 的表格。
- 空循环本身产生零个 row。若存在 header，则 header-only table 合法并生成一个重复表头行；header 与 row 都不存在时表格无语义行，仍以 `InvalidTableArgument` 拒绝。无论是 schema、展开预算、header placement、span 还是 occupancy 错误，都在 emitter 前闭合且保持 destination 未写入。



### 3.9 条件、match 和有限循环

```text
if total > threshold {
  paragraph [销售额已超过目标。]
} else {
  paragraph [销售额尚未达到目标。]
}

match trend_of(0.08) {
  Trend.up => paragraph [增长]
  Trend.flat => paragraph [持平]
  Trend.down => paragraph [下降]
}

for row in sales.rows {
  sales_line(row)
}
```

以下规则描述完整语言目标；v0.23 当前切片收窄为 enum/option 的 expression/block match、单名 option binding、`_` fallback、`??` 与 `?.`。解构、多 clause comprehension、guard、literal/open-domain match、`take` 和 `tree.flatten` 仍未实现。

- markup match arm 固定承载 block sequence；表达式 match arm承载单个 expression。
- enum match 必须覆盖全部 variant或使用 `_`。
- option match 使用 `none` 与单名 present binding，或使用 `_`；binding 仅在对应 arm scope 可见。
- for pattern 支持单名或固定元组解构；不支持 break/continue。
- filtering 使用 comprehension；提前截断使用审计过的 `take`。
- `tree.flatten(tree, order: depth_first)` 返回受预算限制的 `list<{ value, depth, path }>`；输入必须无环。

### 3.10 函数与组件

当前可执行语法：

```text
fn line_total(quantity: int, price: decimal) -> decimal = quantity * price

component sales_line(
  description: string,
  quantity: int,
  price: decimal,
) -> blocks {
  paragraph [
    **{{ description }}**：{{ quantity }} × {{ price }} = {{ line_total(quantity, price) }}
  ]
}

component badge(text: string) -> inline [**{{ text }}**]

document {
  sales_line("Consulting", quantity: 3, price: 1250.00)
  paragraph [Status: {{ badge("approved") }}]
}
```

约束：

- `fn` 返回数据类型，函数体是单个纯表达式；`component` 返回 `inline` 或 `blocks`，组件体必须使用相应 content grammar。
- `fn`/`component` 不是一等值：不能放入变量、list、record，不能作为参数或返回值。
- 调用目标与 content kind 静态解析；直接和互递归都由 callable DAG 校验在编译期拒绝。
- 参数必须显式标注类型。default 只能引用声明中更早的 callable 参数；无隐式 conversion。
- 当前支持 positional/named argument、默认参数和 lexical parameter locals；没有 variadic、方法重载、泛型函数、用户 trait 或 tail-content 参数。
- 完整语言仍计划允许经过审计的 builtin、imported pure symbol 与 `body:` content 参数；这些不是 v0.21 已实现能力。

### 3.11 文档结构与构造器

顶层无 document 时，所有 section 构成隐式 document。无 section 的正文进入隐式默认 section。

```text
document(compatibility: word_365) {
  section(
    page: (size: a4, margin: 25mm),
    columns: 1,
  ) {
    header(kind: first) {
      paragraph [首页页眉]
    }

    paragraph(style: word.styles.normal) [正文]
  }
}
```

核心构造器：

| 构造器 | 主要参数 | HIR 意图 |
|---|---|---|
| `document` | compatibility、defaults | DocumentIntent |
| `section` | page、columns、line_numbering、break、regions | Section |
| `header`、`footer` | first、even、default | HeaderFooterCatalog |
| `paragraph` | style、role、properties | Paragraph |
| `heading` | level、style | Heading paragraph |
| `list`、`item` | kind、start、level、style | ListBlock/ListItem |
| `table`、`header`、`row`、`cell` | layout、width、columns、span、content_control、body | Table/TableRow/TableCell |
| `figure` | caption、alt、placement | Figure |
| `image` | source、size、alt、placement | Asset intent |
| `textbox` | width、height、position、wrap、margins、locks | Floating textbox/independent story |
| `link` | url、tooltip | Hyperlink |
| `label` | name、kind | Symbol |
| `bookmark` | name、inline body | Named inline range/Symbol |
| `note` | kind、body | Footnote/Endnote intent |
| `math` | display、expression | OMML semantic math |
| `code`、`quote` | style、language | Semantic block |
| `span`、`text` | style、character properties | Inline content |
| `page_break`、`line_break`、`tab`、`symbol` | typed options | Inline control |
| `content_control` | kind、alias、tag、lock、binding | SDT |
| `data_store` | item_id、xml | CustomDataStore |
| `word.*` | typed field parameters | FieldIntent |
| `unsafe.ooxml` | parent、reason、raw | UncheckedRequest |

当前 v0.10 merged-table 垂直切片在固定绝对列宽表格上开放语义合并单元格：

```text
table(
  columns: [30mm, 30mm, 30mm],
  rows: [
    [(content: "跨两行两列", row_span: 2, column_span: 2), "右上"],
    ["右下"],
  ],
)
```

- 普通字符串 cell 等价于 `row_span: 1, column_span: 1`。结构化 cell 是 `(content: <string>, row_span: <positive integer>, column_span: <positive integer>)`；`content` 必填，两个 span 省略时均为 1。
- 每行 cell 从左到右放入下一个未占用逻辑列；上方纵向合并占用的列自动跳过，调用者不写 continuation placeholder。
- HIR 只保存正的语义 span。HIR → MIR 建立完整矩形 occupancy grid，拒绝越界、交叉占用和未完整覆盖的行；任一错误都在 emission 前返回稳定诊断且输出为空。
- LIR 才出现 horizontal grid span 与 vertical merge restart/continue；emitter 按 `w:tcW` → `w:gridSpan` → `w:vMerge` 顺序生成 `w:tcPr`。
- v0.10 当时只接受正的 `pt`/`mm`/`cm`/`in` 固定列宽和 string cell content；v0.11 开放复杂宽度，v0.24 开放 rich block cell，v0.25 已开放标准 table/row/cell 直接格式。命名 table style、条件 banding/`tblLook` 与 table style 继承仍未开放。

当前 v0.11 complex-table-width 垂直切片开放 typed layout、table width 和 preferred column width：

```text
table(
  layout: autofit,
  width: 100%,
  columns: [auto, 40mm, 25%],
  rows: [["自适应", "绝对宽度", "百分比"]],
)
```

- `layout` 可省略或取 `fixed|autofit`；全绝对列宽省略时推导为 `fixed`，含 `auto`/百分比列时推导为 `autofit`。
- `width` 可省略或取 `auto`、正的 `pt`/`mm`/`cm`/`in` 绝对长度、`0% < value <= 100%` 百分比。省略时，全绝对列宽确定性求和为 table dxa width；其他组合使用 `auto`。
- `columns` 接受上述三类 preferred width，允许 `auto`、绝对长度和百分比混合；显式 `layout: fixed` 不接受 `auto` column。百分比必须能表示为 Word 的 1/50 percent。
- HIR 保留 `Auto|Absolute(Length)|Percent(Rational)`；MIR 合法化为 `Auto|Twips|PercentFiftieths`。百分比不会按猜测的页面宽度提前换算。
- 同量纲的合并列确定性求和；跨 `auto`/absolute/percent 的 mixed-width merge 没有可精确相加的 preferred width，因此保留 grid span 而不伪造 `w:tcW`。
- LIR/emitter 写 `w:tblW`、`w:tblLayout` 和可选 `w:tcW`；`w:gridCol/@w:w` 只接收合法 twips，auto/percent grid column 省略该属性。既有全绝对 fixed table 的 OOXML 结构保持不变。

当前 v0.24 dynamic-table 垂直切片在上述同一 table intent 上增加 body 形式；旧参数形式继续兼容，但不能与 body 混用。body 中的 header/row/cell 及其 `if`/`match`/`for` 在 Pure Frontend 实例化；inline cell 归一化为单个 paragraph，block cell 保留 `Vec<Block>`，row/cell content control 与 rich child blocks 随既有 Core → HIR → MIR → LIR 路径传播。MIR 仍是唯一 occupancy/width 求解点，并在分配 row-major matrix 前限制最多 1,000,000 slot。

#### 当前 v0.25 table/row/cell 标准直接格式切片

v0.25 在 v0.24 body grammar 上加入 typed 直接格式，不引入 string property bag，也不把 OOXML QName 暴露给 DSL：

```text
table(
  layout: fixed,
  width: 100%,
  columns: [50%, 50%],
  alignment: center,
  indent: 12pt,
  direction: rtl,
  cell_spacing: 2pt,
  cell_margins: (top: 2pt, left: 4pt, bottom: 2pt, right: 4pt),
  borders: (
    top: (style: single, size: 0.5pt, color: #1F4E79),
    inside_horizontal: (style: dashed),
    inside_vertical: (style: dotted)
  ),
  shading: (fill: #DDEEFF, pattern: clear)
) {
  header(height: (value: 20pt, rule: exact), allow_split: false) {
    cell(
      margins: (top: 3pt, left: 4pt, bottom: 3pt, right: 4pt),
      borders: (diagonal_down: (style: single)),
      shading: (fill: #ABCDEF, pattern: clear),
      vertical_alignment: center,
      text_direction: vertical,
      wrap: false,
      fit_text: true
    ) [表头]
    cell [值]
  }
  row(height: 12pt, allow_split: true) {
    cell [正文]
    cell { paragraph(spacing: (line: (multiple: 1.5))) [富文本单元格] }
  }
}
```

- `table` 新增 `alignment: start|center|end`、非负绝对长度 `indent`、`direction: ltr|rtl`、非负绝对长度 `cell_spacing`、四边可选但至少一边存在的 `cell_margins`、`borders` 与 `shading`。table border 支持 `top|left|bottom|right|inside_horizontal|inside_vertical`；单边 border record 与 paragraph border 共用 style/size/space/color 值域，shading 共用 fill/color/pattern 值域。
- `header`/`row` 新增 `height` 与 `allow_split`。裸绝对长度等价于 `height: (value: ..., rule: at_least)`；record 的 `value` 必填，`rule` 为 `at_least|exact`。`allow_split` 保留 explicit false/true；header 构造本身表示重复表头，不另设会与 placement 冲突的 `repeat_header` 开关。
- body `cell` 新增 `margins`、`borders`、`shading`、`vertical_alignment: top|center|bottom`、六值 `text_direction`、`wrap` 与 `fit_text`。cell border 还支持 `diagonal_down|diagonal_up`。legacy `header:`/`rows:` cell 继续是兼容输入；row/cell 直接格式只在 lossless body grammar 中表达。
- 字体、字号、字符间距、行距、段落对齐和分页控制不在 cell 上复制第二套属性；rich block cell 内继续使用既有 `paragraph`/`span` typed format。`layout: fixed|autofit`、preferred width、row/column span 与 content control 也继续走原有路径。
- Core/HIR 保留绝对长度、方向、border/shading 和 explicit bool 意图；MIR 把表格长度正规化为 twips，并让纵向 continuation cell 继承起始 cell 的直接格式；LIR 只接收 schema-ready 值。`allow_split` 在 emission seam 反向映射为 `w:cantSplit`，`wrap` 反向映射为 `w:noWrap`。
- emitter 严格按 `CT_TblPr`、`CT_TrPr`、`CT_TcPr` 内容模型写 `w:bidiVisual/w:tblW/w:jc/...`、`w:trHeight/w:cantSplit/w:tblHeader` 与 `w:tcBorders/w:shd/w:noWrap/w:tcMar/w:textDirection/w:tcFitText/w:vAlign`；省略值不生成节点，显式 false 用 `w:val="0"` 保留。
- 非法枚举、负长度、空 margin/border record、未知/重复字段或错误值类型均在 package emission 前产生稳定诊断并保持 no-write。有效输出覆盖 deterministic bytes、实际 CLI DOCX 生成与 OOXML schema validation。

v0.26 已完成 page/section 标准版式。后续标准格式切片依次为：

1. 多级 numbering/list：编号格式、level text、缩进、重启、续编和 paragraph/run level formatting；
2. 完整 style/theme：自定义 `based_on`、`next`、`link`、table/numbering style、document defaults 和完整主题色槽；
3. image/figure：自动尺寸、crop、rotation、effects、caption 和浮动图片。

每个切片继续复用现有 typed format/value 类型，在 Core/HIR/MIR/LIR 各层保持独立类型，并以 deterministic bytes、invalid no-write 和 OOXML schema validation 作为完成条件。完成这些标准格式能力后再进入 Word 365 扩展。

#### 当前 v0.26 page/section 标准版式切片

```text
section(
  page: (
    size: a4,
    orientation: landscape,
    margin: (top: 20mm, right: 21mm, bottom: 22mm, left: 23mm),
    header_distance: 12mm,
    footer_distance: 13mm,
    gutter: 5mm,
    mirror_margins: true,
  ),
  columns: (count: 3, spacing: 12mm, separator: false),
  line_numbering: (count_by: 5, restart: page),
) {
  paragraph [横向三栏正文]
}
```

- 文件可直接包含一个或多个 `section { ... }`，也可把它们放在显式 `document { ... }` 中；同一 document 不允许同时出现 unscoped body block 和显式 section。`page`、`columns` 与 `line_numbering` 均可省略且不可重复；省略后不伪造对应 OOXML。
- `page.size` 必填，取 `a3|a4|a5|letter|legal|tabloid`，或 `(width: <length>, height: <length>)`。自定义宽高必须是可转换为 `1..=31680` twips（最大 22in）的正 `pt|mm|cm|in` 长度。`orientation` 可省略或取 `portrait|landscape`；预设纸型在 landscape 时确定性交换宽高，自定义纸型的显式方向必须与宽高关系一致。
- `page.margin` 必填，接受四边统一的非负绝对长度，或四个必填字段 `top|right|bottom|left` 的 record；各值最大 22in。`header_distance`、`footer_distance`、`gutter` 也是非负且最大 22in，默认分别为 `0.5in`、`0.5in`、`0`。`mirror_margins` 是可选 bool，显式 `false` 不会退化成省略。
- `columns` 保留旧的 `1..=45` 整数简写，并新增 `(count: 1..=45, spacing: <nonnegative length>?, separator: bool?)`。当前只生成等宽栏；`spacing` 是相邻栏间距，`separator` 控制栏间分隔线，显式 `false` 生成 `w:sep="0"`。逐栏宽度与不等宽栏尚未开放。
- 旧写法 `page: (size: a4, margin: <positive length>)` 和 `columns: <integer>` 保持相同默认 header/footer distance、gutter、纸张 twips 与 XML 结构。无显式 section 的 consumer-default 隐式 section 仍不生成 `w:sectPr`，因此最小 DOCX 字节不变。
- Core/HIR 以各层独立的 `SectionFormat`、`PageSetup`、`PageSize`、四边 `PageMargins`、`ColumnLayout` 和三态 bool 保存语义意图；MIR 统一正规化为 Word twips 和 schema enum；LIR 只接收 schema-ready page/columns 值。emitter 按 `CT_SectPr` 次序写 header/footer references、`w:type`、`w:pgSz`、`w:pgMar`、`w:mirrorMargins`、`w:lnNumType`、`w:cols`、`w:titlePg`，不在序列化阶段推断或修复版式。
- 非末节的 `sectPr` 仍放入该节末段落的 `w:pPr` 并显式使用 `nextPage`，末节放入 `w:body/w:sectPr`。非法枚举、范围、方向/尺寸矛盾、缺失/未知/重复 record 字段或错误值类型都在 package emission 前产生稳定诊断并保持 no-write；有效输出覆盖 legacy XML regression、deterministic library/CLI bytes 与 OOXML schema validation。
- `line_numbering` 继续是独立 record：`count_by: 1..=100`、`start: 0..=32767`、`restart: continuous|page|section`、`distance: auto|<nonnegative length>`；字段可省略，默认分别为 `1/0/continuous/auto`。它生成 `w:lnNumType`，不与 paragraph 的 `line_numbering: include|suppress` 混为一个开关。

当前 v0.12 header/footer story 垂直切片在显式 section 中开放六个独立槽位：

```text
section {
  header(kind: default) {
    paragraph [默认页眉]
  }
  header(kind: first) {
    paragraph [首页：第 {{ word.page_number() }} 页]
  }
  footer(kind: even) {
    paragraph [偶数页：{{ word.page_count() }} 页]
  }
  paragraph [正文]
}
```

- `header`、`footer` 必须位于显式 `section` 内；唯一参数 `kind` 必填，取 `default|first|even`，缺失、未知值、重复参数与同节重复 kind 都在 emission 前返回稳定诊断。
- region body 不能为空，当前复用 section 的 block grammar 子集，支持 prose/paragraph、list、table、image 和 typed inline field；region 内不能再声明 section/header/footer。
- 每个 region 在 HIR 中是独立 `Flow`，由 section 的 `HeaderFooterBinding` 按 header/footer × default/first/even 槽位拥有；MIR 把这些 flow 分配为独立 `Story`，不把页眉页脚内容拼入正文。
- 六个槽位分别按 OOXML section 语义继承：本节某槽声明 `Owned` 时只覆盖该槽；未声明的槽继续继承上一节同槽，首节未声明槽为空。当前语法没有显式“清除已继承槽位”操作。
- 有效 `first` 槽位使对应 section 生成 `w:titlePg`；文档任一有效 `even` 槽位使 `word/settings.xml` 生成 `w:evenAndOddHeaders`。
- 每个 region 生成独立 `/word/headerN.xml` 或 `/word/footerN.xml`。图片 relationship 相对于所属 region part 写入其局部 `.rels`；正文 `document.xml.rels` 只拥有到 header/footer part 的关系。所有 part、relationship 和 content type 都由 LIR package plan 确定性分配。
- region 中的 `word.page_number()`、`word.page_count()`、`word.ref(name:)`、`word.page_ref(name:)` 与正文采用相同 field 表示，且允许声明同段 inline bookmark range；只有实际包含字段的 story 才要求 `w:updateFields`。页眉页脚当前不支持嵌套 region、脚注尾注、批注修订及除 v0.17 typed textbox 之外的 floating drawing；v0.18 SDT 使用与正文相同的 typed content-control lowering，并按 story 局部需求声明 `w14`/`w15` MCE。

当前 v0.13 footnote/endnote story 垂直切片把注释声明为正文中的 typed inline reference，并把正文放入独立 story：

```text
paragraph [
  正文说明 note(kind: footnote) {
    paragraph [脚注正文，可含 **富文本** 与 {{ word.page_number() }}。]
    list(kind: unordered) {
      item [脚注中的列表项]
    }
  }。
]

paragraph [
  补充说明 note(kind: endnote) {
    paragraph [尾注正文。]
  }。
]
```

- `note` 只能出现在主文档的 inline content 中；唯一参数 `kind` 必填，取 `footnote|endnote`。缺失、重复、未知参数或非法值都在 emission 前返回稳定诊断，输出保持未写入。
- `note` 使用“行内锚点 + 独立非空 block body”。body 复用当前 block grammar，可含 prose/paragraph、list、table、image 和 typed field；body 内不能声明 section/header/footer，也不能递归嵌套 `note`。
- Core/HIR 保存一个按首次引用顺序注册的 `NoteCatalog`，正文只保存 typed note handle；每个 note body 在 HIR 中拥有独立 `Flow`，在 MIR 中成为独立 footnote/endnote `Story`，不会拼入 main story。
- MIR → LIR 分别为脚注和尾注按 `1..` 独立分配稳定 OOXML ID；调用者不可传入 `w:id`。LIR 自动加入 ID `-1` 的 separator 与 ID `0` 的 continuation separator，并把普通条目分别装入 `word/footnotes.xml` 与 `word/endnotes.xml`。
- emitter 在正文写 `w:footnoteReference`/`w:endnoteReference`，在注释正文首段写对应 reference marker；package plan 同步生成 main-document relationship、content type，以及注释 story 内图片的 part-local relationship。
- 注释正文中的 dirty field 与其他 story 一样触发 `word/settings.xml` 的 `w:updateFields`。当前不开放自定义标记、编号格式/起始值/重启策略、节级 `footnotePr/endnotePr`、continuation notice 和跨 story note。

当前 v0.14 bookmark/reference 垂直切片使用显式双中括号 range 语法与全命名参数，并把低层书签范围与未来的题注 label 分开：

```text
paragraph [
  参见 {{ word.ref(name: "gross_margin") }}，
  位于第 {{ word.page_ref(name: "gross_margin") }} 页。
]

paragraph [
  [[bookmark(name: "gross_margin") [**毛利率**]]
  是销售收入与销售成本之差。
]
```

- `[[bookmark(name: "...") [inline content]]` 是明确包围 inline 内容的 range primitive。双中括号是 range 边界，内部单中括号承载正文；range 必须非空，且当前只能位于一个 inline sequence/段落内，不能跨段或跨 block。
- bookmark 可声明在 main、header 或 footer story 中；逻辑符号表在这些非注释 story 间全局共享，因此引用可以前置，也可以跨 main/header/footer 解析。footnote/endnote story 禁止声明 bookmark，避免不可预测的 Word 引用作用域。
- `name` 必填且必须是非空字符串；重复参数、未知参数、重复逻辑名和未定义引用都在 emission 前返回稳定诊断，并保持目标输出未写入。
- 逻辑名只在 Core/HIR 中用于符号解析；HIR 使用 typed `HirBookmarkId`，MIR 使用同段 `RangeEvent` 与 run-boundary，LIR 再分配稳定 OOXML ID 和 `DslBookmarkN` lexical name。源码字符串不得直接拼入 field instruction。
- `word.ref(name:)` 与 `word.page_ref(name:)` 是 typed field intent，不是另一套平行 inline 节点。当前分别生成 ` REF DslBookmarkN \h ` 与 ` PAGEREF DslBookmarkN \h ` 的 `w:fldSimple`，固定 `dirty=true`、可点击、无 cached result；`word/settings.xml` 按需启用 `w:updateFields`。
- emitter 在 range 的 run boundary 写配对的 `w:bookmarkStart/@w:id,@w:name` 与 `w:bookmarkEnd/@w:id`。ID 从 `0`、lexical name 从 `DslBookmark1` 按声明顺序确定性分配；用户不能指定 OOXML ID 或 lexical name。
- `label` 保留给未来 caption/`SEQ` 语义，不在本切片中把 standalone label 伪装成有文本结果的 REF target。当前也不开放空/跨段 range、任意 field switches、table/figure/caption label 与 `SEQ`。

当前 v0.15 legacy comment 垂直切片继续复用显式 range 语法，但把锚定文本与独立批注正文分开：

```text
paragraph [
  Before [[comment(author: "Alice", initials: "AL") [**reviewed text**] {
    paragraph [Please revise this claim.]
    list(kind: unordered) {
      item [Check the source.]
    }
  }] after.
]
```

- `[[comment(...) [anchor inline content] { body blocks }]` 表示一个传统 Word 批注。`anchor` 必须非空，当前只允许位于 main story 的单个 inline sequence/段落内；`body` 必须至少含一个 block。
- `author` 是必填非空字符串；`initials` 是可选参数，但出现时也必须是非空字符串。缺失、重复、未知参数、非法参数类型、空 anchor/body、嵌套 comment，以及 header/footer、footnote/endnote story 中的 comment 都在 emission 前返回稳定诊断，输出保持未写入。
- body 复用当前 block grammar，可含 prose/paragraph、list、table、image 和 typed field；不能声明 section/header/footer、note、bookmark 或另一个 comment。body 是独立 comment story，不与 anchor 的 main story 内容拼接。
- Core 以 `CommentCatalog` 按源码声明顺序注册 typed comment handle；HIR 保存 author、可选 initials、独立 body `Flow` 与 anchor inline range；MIR 为 comment body 建立独立 story，并把 anchor 降为同段 `CommentStart`/`CommentEnd` run-boundary events。comment 与 bookmark 可共享同一 range-event seam，所有边界都是 run-merge barrier。
- LIR 按声明顺序分配 `w:id = 0..`。emitter 在 anchor story 生成配对的 `w:commentRangeStart`/`w:commentRangeEnd`，紧随 end marker 生成带相同 ID 的 `w:commentReference` run；批注正文写入 `word/comments.xml` 的 `w:comment`，并按需生成 main-document relationship、content type 与 comment-body 图片的 part-local relationship。
- 本切片只生成 legacy comments。它不伪造 `w:date`，也不生成 replies/thread、resolved 状态、people、commentsExtended、commentsIds、commentsExtensible、reaction 或 durable ID；这些属于未来 Word 365 profile。跨段 anchor、跨 story anchor 和无锚点批注同样未开放。

当前 v0.16 insertion/deletion revision 垂直切片沿用同一显式 range seam，但只开放可确定生成的同段正文修订：

```text
paragraph [
  Before [[revision(
    kind: delete,
    author: "Alice",
    date: "2026-08-25T10:30:00Z",
  ) [old **text**]]
  [[revision(kind: insert, author: "Bob") [new **text**]] after.
]
```

- `[[revision(kind:, author:, date:) [inline content]]` 表示正文中一个非空的 tracked insertion/deletion range。`kind` 必填且只能是裸枚举值 `insert|delete`；`author` 必填且是非空字符串；`date` 可选，但出现时必须是严格 RFC 3339 字符串。编译器绝不读取当前时钟或自动补日期。
- 当前只允许 main story 内单个 inline sequence/段落的 range；内容可嵌套 `**`、`*`、`__`、`^`、`~`、`~~` 字符格式，但拒绝 field、bookmark、comment、note、nested revision，以及 header/footer/footnote/endnote/comment story。所有缺失、重复、未知、非法、空内容、嵌套和 story 错误都在 emission 前诊断，输出保持未写入。
- Core、HIR、MIR 分别使用独立的 typed revision ID/catalog。MIR 把 range 降为段落 run-boundary `RevisionStart`/`RevisionEnd` 事件，并将边界设为 run-merge barrier；LIR 按源码注册顺序分配稳定 `w:id = 0..`，author/date 保留 source provenance 并执行 XML 1.0 字符校验。
- emitter 对 insertion 生成 `w:ins/@w:id,@w:author` 和可选 `@w:date`，内部 run 仍写 `w:t`；对 deletion 生成对应 `w:del`，内部每个文本 run 必须写 `w:delText`，保留 run properties 与 `xml:space`。修订前后的普通 run 不得被跨边界合并。
- v0.16 只持久化已有插入/删除 markup；不会自动生成 `word/settings.xml` 的 `w:trackRevisions`。是否让 Word 对后续用户编辑继续跟踪属于独立 document-policy 能力。move、属性/表格修订、rsid、接受/拒绝修订与 Word 365 协作元数据尚未开放，不能静默近似。




当前 v0.3 的可执行子集把 `image` 定义为 block constructor：

```text
image(
  source: "assets/logo.png",
  size: (width: 40mm, height: 20mm),
  alt: "公司标志",
)
```

- `source`、`size.width`、`size.height`、`alt` 均必填；尺寸只接受正数 `pt`/`mm`/`cm`/`in` 绝对长度。
- 只接受 PNG/JPEG 字节；媒体类型由签名检测，不信任扩展名。
- 当前 placement 固定为 block-level inline；`placement`、crop、rotation、effects、caption、外部 URL 和自动尺寸等参数显式拒绝。
- 宿主通过 `Compiler::build_with_assets` 注入 `AssetStore`；`FileSystemAssetStore` 是受根目录约束的默认文件实现。相同图片字节在一个文档中共享媒体部件。
- alt text 进入 DrawingML 非视觉属性并执行 XML 1.0 字符校验；任何语义、资产或格式错误都在 emitter 前返回，输出保持未写入。

当前 v0.17 的可执行子集新增 block-level floating `textbox`：

```text
textbox(
  width: 140pt,
  height: 70pt,
  x: -10pt,
  y: 8pt,
  horizontal_relative_to: margin,
  vertical_relative_to: paragraph,
  wrap: square,
  wrap_margins: (top: 4pt, right: 5pt),
  margins: (top: 3pt, right: 6pt, bottom: 3pt, left: 6pt),
  z_index: 2,
  allow_overlap: true,
  lock_anchor: true,
  lock_position: true,
  lock_size: false,
  visible: true,
  name: "旁注",
) {
  paragraph [文本框是独立 story，可含普通 block。]
}
```

- `width`/`height` 必填且必须为正绝对长度；`x`/`y` 接受 signed 绝对长度，默认 `0pt`。水平参考系为 `page|margin|column|character`，垂直参考系为 `page|margin|paragraph|line`，默认 `column`/`paragraph`。
- `wrap` 为 `none|square|tight|through|top_and_bottom|behind_text|in_front_of_text`。square/tight/through 使用 `wrapText="bothSides"`；tight/through 生成确定矩形 `wp:wrapPolygon`；behind/in-front 共同使用 `wrapNone`，由 `behindDoc` 区分。
- `margin`（统一值）与 `margins`（四边）互斥，表示 `wps:bodyPr` 内边距；都省略时固定写 Word 兼容默认 `left/right=0.1in`、`top/bottom=0.05in`。`wrap_margins` 表示对象与正文四边距离，省略的边为零。
- `z_index` 映射 `relativeHeight`；`allow_overlap`、锚点/位置/尺寸锁和 `visible` 分别进入 `wp:anchor`、`wp:docPr`、`wps:cNvPr` 与 `a:spLocks`。默认名称按源码顺序为 `Text Box N`。
- body 必须非空，可含 paragraph/prose、heading、list、table、image 与 typed field；禁止嵌套 textbox。HIR 用 `HirFlowId`，MIR 建立独立 textbox story，避免递归尺寸类型。
- LIR 在所属 part 内让 textbox 与 inline image 共用 source-order drawing-ID 计数器；emitter 生成 `w:drawing/wp:anchor/a:graphic/wps:wsp/wps:txbx/w:txbxContent`，按需声明 `wp`/`a`/`wps` 命名空间并保持 nested image relationship 属于实际 story part。

显式 heading：

```text
heading(level: 4, style: heading_1) [深层标题]
```

简单 heading 使用 Markdown sugar：

```text
# 一级标题
## 二级标题
### 三级标题
```

### 3.12 Word 域与文档动态语义

Word 域通过 `word` 命名空间构造 HIR，不在 DSL evaluator 中执行；域在 OOXML 中有独立的持久化结构与指令语法 [源20]：

```text
paragraph [第 {{ word.page_number() }} 页，共 {{ word.page_count() }} 页]

word.toc(
  levels: 1..=3,
  include_page_numbers: true,
  hyperlinks: true,
)

paragraph [参见 {{ word.ref(name: "sales_table") }}，位于第 {{ word.page_ref(name: "sales_table") }} 页。]

paragraph [客户：{{ word.merge_field("CustomerName") }}]
```

| 调用 | HIR |
|---|---|
| `word.page_number()` | PageNumber |
| `word.page_count()` | PageCount |
| `word.date(format:)` | Date field |
| `word.ref(name:)` | CrossReference |
| `word.page_ref(name:)` | PageReference |
| `word.toc(options)` | TableOfContents |
| `word.merge_field(name)` | MergeField |
| `word.document_variable(name)` | DocumentVariable |

规则：

- symbol 名在 resolve 阶段变为 SymbolId；未定义和重复定义是错误。
- v1 不伪造 cached field result；dirty 默认 true，`updateFields` 由生成策略决定。
- Word 域不能参与 DSL if/match/for，因为其结果只在 Word 中确定。
- 任意 raw field instruction 只允许在 unsafe.ooxml 内。
当前 v0.4 field 垂直切片已经实现以下严格子集：

- inline interpolation 仅接受无参数 `word.page_number()` 与 `word.page_count()`；分别形成 typed `PageNumber`、`PageCount` HIR intent。
- block constructor `word.toc` 的 `levels`、`include_page_numbers`、`hyperlinks` 三个参数均必填且不可重复；`levels` 只接受闭区间 `M..=N`，边界须满足 `1 <= M <= N <= 9`；两个开关只接受 `true`/`false`。
- HIR 不保存 raw field instruction。MIR `WordFieldPlan` 保存 typed instruction、`cached_result = None`、`dirty = true`、`locked = false` 和 representation；PAGE/NUMPAGES 使用 simple field，TOC 使用 complex field。
- LIR 按需加入 `/word/settings.xml`、main-document settings relationship、settings content type 和 `w:updateFields w:val="true"`；不含 dirty field 的既有包不增加 settings part。
- 编译器**只持久化域及打开时更新策略**：它不分页、不计算 PAGE/NUMPAGES、不生成 TOC 条目，也不更新 cached result。实际结果须由 Word/WPS 等支持域更新的 consumer 在打开或显式更新域时产生。
- 其他 `word.*` 调用、未知 TOC 参数、非法范围/布尔值均返回稳定诊断，且 emitter 不运行、输出保持未写入。


### 3.13 内容控件

v0.18 有四种 placement，全部归一化为同一份 typed properties：

```text
paragraph [Customer: content_control(
  kind: plain_text,
  alias: "Customer",
  store: project,
  xpath: "/project/customer",
  prefix_mappings: "xmlns:p='urn:example:project'",
)[Acme]]

content_control(kind: rich_text, appearance: tags) {
  paragraph [Rich body]
}

table(columns: [1in], rows: [
  (content_control: (kind: group), cells: [
    (content_control: (kind: plain_text), text: "cell"),
  ]),
])
```

- placement 为 inline、block、table row 或 table cell。inline 只包装同段非空 inline；block 可包装 rich blocks。`repeating_section` 与 `repeating_section_item` 只允许 block placement，并可按 Word 的结构嵌套。
- 公共属性为 `id`、`alias`、`tag`、`lock`、`placeholder`、`temporary`、`appearance`、`color`、`store`、`xpath` 和 `prefix_mappings`。`store` 与 `xpath` 必须同时出现；prefix mappings 不能脱离绑定出现。
- kind 为 `rich_text`、`plain_text`、`combo_box`、`drop_down_list`、`date`、`picture`、`checkbox`、`group`、`building_block`、`equation`、`citation`、`bibliography`、`repeating_section`、`repeating_section_item`。kind-specific 属性分别承载 multiline、choice items/last value、日期显示、checked 状态/符号/字体、building-block gallery/category 和 repeating-section 标题/插删策略。
- 显式 `id` 范围为 `1..=0x3FFF_FFFF`；省略时按全 document source order 从 `0x4000_0000` 稳定分配并避开已占用值。ID、store binding 和 kind-specific 约束在 Core 前闭合，错误时不写 DOCX。
- `checkbox` 使用 Word 2010 `w14`，appearance/color/repeating section 使用 Word 2012 `w15`；每个 main/header/footer/note/comment/textbox story 只在实际需要时声明 namespace 和 `mc:Ignorable`。
- SDT 属性进入 `ContentControlProperties`；binding 在 Core/HIR/MIR/LIR 中始终引用 typed `CustomXmlStoreId`，只有 package emission 才解析为 custom XML part relationship。控件显示内容由 DSL 生成，运行期 binding 更新仍由 Word 决定。
- v0.24 body grammar 通过 `row(content_control: (...))` 与 `cell(content_control: (...))` 直接表达同一两种 placement；展开实例中的动态 bool 属性先固化，再进入原有 `ContentControlProperties`，不会形成新的表格专用 SDT 模型。

### 3.14 unsafe 边界

```text
unsafe.ooxml(
  parent: qname("w:sectPr"),
  reason: "目标厂商要求保留扩展标记",
) {
  namespace("vendor", "https://example.com/vendor")
  raw xml"""<vendor:trackChanges vendor:mode="strict"/>"""
}
```

- reason 必填，并进入 manifest。
- raw 必须 well-formed；formatter 逐字节保留。
- typed hole `{{ rel("asset_name") }}` 和 `{{ part("resource_name") }}` 由 emitter 分配关系与部件名。
- raw 中拒绝硬编码 `rId7` 和包路径。
- 即使 unsafe，也不能绕过 Part URI、关系完整性、content type、namespace binding 和 XML well-formed 检查。
- 默认 `ValidatedOnly` 不输出含 unchecked site 的包；宿主必须显式选择 `AllowUnchecked`。

### 3.15 完整示例

模块 `lib/format.wdoc`：

```text
fn money(value: decimal, currency: string, locale: string) -> string =
  format.decimal(
    value,
    locale: locale,
    style: currency,
    currency: currency,
    minimum_fraction_digits: 2,
    maximum_fraction_digits: 2,
    rounding: half_even,
  )

fn percent(value: decimal, locale: string) -> string =
  format.decimal(
    value * 100.00,
    locale: locale,
    style: percent,
    minimum_fraction_digits: 1,
    maximum_fraction_digits: 1,
    rounding: half_even,
  )
```

主文件 `report.wdoc`：

```text
import "lib/format.wdoc" as format

params {
  quarter: int
  customer: string
  show_appendix: bool = false
}

type Sale = {
  region: string,
  amount: decimal,
  growth: decimal,
}

enum Trend { up, flat, down }

metadata {
  title: "季度销售报告"
  author: ["销售部"]
  language: "zh-CN"
}

theme {
  primary: #1F4E79
  fonts: (major: "Aptos Display", minor: "Source Han Sans SC")
}

style heading_1: paragraph {
  based_on: word.styles.normal
  font: (family: theme.fonts.major, size: 18pt, bold: true)
  color: theme.primary
  spacing: (before: 12pt, after: 6pt)
  keep_with_next: true
}

style table_plain: table {
  header_bold: true
  borders: all
  cell_padding: 2mm
}

data sales: data_table<Sale> = csv("data/sales.csv", schema: Sale)

data_store project {
  item_id: uuid"B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B"
  xml: xml"""
    <project>
      <customer>{{ params.customer }}</customer>
    </project>
  """
}

fn trend_of(growth: decimal) -> Trend =
  if growth > 0.00 {
    Trend.up
  } else if growth == 0.00 {
    Trend.flat
  } else {
    Trend.down
  }

component sales_line(row: Sale) -> blocks {
  paragraph [
    **{{ row.region }}**：
    {{ format.money(row.amount, currency: "CNY", locale: "zh-CN") }}，
    {{ format.percent(row.growth, locale: "zh-CN") }}
  ]
}

section(
  page: (size: a4, margin: 25mm),
  columns: 1,
) {
  header {
    paragraph [{{ params.customer }} — 第 {{ word.page_number() }} 页]
  }

  # Q{{ params.quarter }} 销售概览

  let total = sum([row.amount for row in sales.rows])

  总销售额：{{ format.money(total, currency: "CNY", locale: "zh-CN") }}。

  主要区域：

  for row in sales.rows {
    match trend_of(row.growth) {
      Trend.up => sales_line(row)
      Trend.flat => sales_line(row)
      Trend.down => sales_line(row)
    }
  }

  label(name: "sales_table", kind: table)
  table(
    columns: [auto, 40mm, 30mm],
    header: ["区域", "金额", "增长"],
    rows: [
      [
        row.region,
        format.money(row.amount, currency: "CNY", locale: "zh-CN"),
        format.percent(row.growth, locale: "zh-CN"),
      ]
      for row in sales.rows
    ],
    caption: "销售明细",
    style: table_plain,
  )

  content_control(
    kind: plain_text,
    alias: "客户",
    binding: (store: project, xpath: "/project/customer"),
  ) [
    {{ params.customer }}
  ]

  if params.show_appendix {
    ## 附录

    word.toc(levels: 1..=2, include_page_numbers: true, hyperlinks: true)
  }

  结尾。参见 {{ word.ref(name: "sales_table") }}，位于第 {{ word.page_ref(name: "sales_table") }} 页。
}
```

---

## 4. Core 文法与语义

### 4.1 词法 EBNF

下列 EBNF 使用 `{ X }` 表示重复，`[ X ]` 表示可选，`|` 表示选择；引号内是终结符。Unicode XID 集合由 UAX #31 定义 [源19]。

```ebnf
file              = spacing, { top_item, spacing } ;
top_item          = import_decl | params_decl | metadata_decl | theme_decl
                  | type_decl | enum_decl | style_decl | data_decl
                  | data_store_decl | let_decl | fn_decl | component_decl
                  | document_block | section_block | markup_item ;

identifier        = (xid_start | "_"), { xid_continue | "_" } ;
qualified_name    = identifier, { ".", identifier } ;
private_name      = "_", (xid_continue | "_"),
                    { xid_continue | "_" } ;
xid_start         = Unicode_XID_Start ;
xid_continue      = Unicode_XID_Continue ;

spacing           = { whitespace | newline | comment | doc_comment } ;
whitespace        = " " | "\t" ;
newline           = "\n" | "\r\n" ;
comment           = "//", { non_newline_char }, [ newline ] ;
doc_comment       = "///", { non_newline_char }, [ newline ] ;
non_newline_char  = Unicode_scalar_except_CR_and_LF ;

decimal_digit     = "0" | "1" | "2" | "3" | "4"
                  | "5" | "6" | "7" | "8" | "9" ;
decimal_digits    = decimal_digit, { decimal_digit } ;
hex_digit         = decimal_digit | "a" | "b" | "c" | "d" | "e" | "f"
                  | "A" | "B" | "C" | "D" | "E" | "F" ;
hex_digits        = hex_digit, { hex_digit } ;

bool_literal      = "true" | "false" ;
none_literal      = "none" ;
auto_literal      = "auto" ;
int_literal       = decimal_digits | "0x", hex_digits ;
decimal_literal   = decimal_digits, ".", decimal_digits, [ exponent ]
                  | decimal_digits, exponent ;
decimal_number    = decimal_literal | int_literal ;
exponent          = ("e" | "E"), [ "+" | "-" ], decimal_digits ;
length_literal    = decimal_number, ("pt" | "mm" | "cm" | "in" | "%") ;
color_literal     = "#", hex_digit, hex_digit, hex_digit, hex_digit,
                    hex_digit, hex_digit,
                    [ hex_digit, hex_digit ] ;

escaped_char      = "\\", ("n" | "r" | "t" | "\\" | "\"" | "'")
                  | "\\u{", hex_digits, "}" ;
double_char       = escaped_char
                  | Unicode_scalar_except_double_quote_backslash_CR_LF ;
single_char       = escaped_char
                  | Unicode_scalar_except_single_quote_backslash_CR_LF ;
multiline_char    = Unicode_scalar_not_starting_triple_double_quote ;
raw_char          = Unicode_scalar_except_double_quote_CR_LF ;
quoted_string     = "\"", { double_char }, "\"" ;
single_quoted_string = "'", { single_char }, "'" ;
multiline_string  = "\"\"\"", { multiline_char }, "\"\"\"" ;
raw_string        = "r\"", { raw_char }, "\"" ;
string_literal    = quoted_string | single_quoted_string
                  | multiline_string | raw_string ;
uuid_literal      = "uuid", quoted_string ;
xml_literal       = "xml", multiline_string ;

literal           = bool_literal | none_literal | auto_literal
                  | decimal_literal | int_literal | length_literal
                  | color_literal | string_literal | uuid_literal
                  | xml_literal ;
range_operator    = "..=" | ".." ;
```

### 4.2 声明与 markup EBNF

```ebnf
import_decl       = "import", string_literal, "as", identifier ;
params_decl       = "params", parameter_fields_block ;
metadata_decl     = "metadata", property_block ;
theme_decl        = "theme", property_block ;
type_decl         = "type", identifier, "=", type_expr ;
enum_decl         = "enum", identifier, "{", enum_variants, "}" ;
style_decl        = "style", identifier, ":", style_kind, property_block ;
data_decl         = "data", identifier, [ ":", type_expr ], "=", expr ;
data_store_decl   = "data_store", identifier, property_block ;
let_decl          = "let", identifier, "=", expr ;
fn_decl           = "fn", identifier, parameter_list, "->", type_expr,
                    "=", expr ;
component_decl    = "component", identifier, parameter_list, "->",
                    ("inline", inline_block | "blocks", block_sequence) ;

parameter_fields_block = "{", { parameter_field }, "}" ;
parameter_field   = identifier, ":", type_expr, [ "=", expr ] ;
property_block    = "{", { property_entry }, "}" ;
property_entry    = identifier, ":", expr ;
enum_variants     = identifier, { [ "," ], identifier }, [ "," ] ;

document_block    = "document", [ argument_list ], block_sequence ;
section_block     = "section", [ argument_list ], block_sequence ;
block_sequence    = "{", { markup_item }, "}" ;
inline_block      = "[", { inline_item }, "]" ;
inline_sequence   = inline_item, { inline_item } ;

markup_item       = prose_line | heading_line | unordered_list
                  | ordered_list | let_decl | if_markup | match_markup
                  | for_markup | call_statement | escaped_prose_line ;
inline_item       = inline_text | interpolation | inline_constructor
                  | revision_range | strong_sugar | emphasis_sugar
                  | underline_sugar | superscript_sugar | subscript_sugar
                  | strikethrough_sugar | code_sugar ;

if_markup         = "if", expr, block_sequence,
                    [ "else", (if_markup | block_sequence) ] ;
match_markup      = "match", expr, "{", markup_match_arm,
                    { markup_match_arm }, "}" ;
markup_match_arm  = pattern, "=>",
                    (block_sequence | inline_block | call_statement) ;
for_markup        = "for", pattern, "in", expr, block_sequence ;

call_statement    = qualified_name, call_content ;
call_content      = argument_list, [ inline_block | block_sequence ]
                  | inline_block | block_sequence ;
inline_constructor = qualified_name, [ argument_list ], inline_block ;
interpolation     = "{{", expr, "}}" ;
revision_range    = "[[", "revision", argument_list, inline_block, "]" ;

prose_line        = inline_sequence, [ newline ] ;
escaped_prose_line = "\\", prose_text, [ newline ] ;
heading_line      = heading_marker, whitespace, inline_sequence,
                    [ newline ] ;
heading_marker    = "#" | "##" | "###" | "####" | "#####" | "######" ;
unordered_list    = unordered_item, { unordered_item } ;
unordered_item    = "-", whitespace, inline_sequence, [ newline ] ;
ordered_list      = ordered_item, { ordered_item } ;
ordered_item      = decimal_digits, ".", whitespace, inline_sequence,
                    [ newline ] ;
strong_sugar      = "**", inline_sequence, "**" ;
emphasis_sugar    = "*", inline_sequence, "*" ;
code_sugar        = "`", code_text, "`" ;
underline_sugar   = "__", inline_sequence, "__" ;
superscript_sugar = "^", inline_sequence, "^" ;
subscript_sugar   = "~", inline_sequence, "~" ;
strikethrough_sugar = "~~", inline_sequence, "~~" ;

prose_text        = PROSE_TEXT_token_from_markup_lexer ;
inline_text       = INLINE_TEXT_token_from_markup_lexer ;
code_text         = CODE_TEXT_token_without_backtick ;
```

### 4.3 Expression EBNF

```ebnf
expr              = if_expr | match_expr | coalesce_expr ;
if_expr           = "if", expr, expr_block, "else",
                    (if_expr | expr_block) ;
match_expr        = "match", expr, "{", expr_match_arm,
                    { ",", expr_match_arm }, [ "," ], "}" ;
expr_match_arm    = pattern, "=>", expr ;
expr_block        = "{", expr, "}" ;

coalesce_expr     = logical_or_expr, [ "??", logical_or_expr ] ;
logical_or_expr   = logical_and_expr, { "||", logical_and_expr } ;
logical_and_expr  = equality_expr, { "&&", equality_expr } ;
equality_expr     = comparison_expr,
                    { ("==" | "!="), comparison_expr } ;
comparison_expr   = range_expr,
                    { comparison_operator, range_expr } ;
comparison_operator = "<" | "<=" | ">" | ">=" | "in"
                    | "not", whitespace, "in" ;
range_expr        = additive_expr, [ range_operator, additive_expr ] ;
additive_expr     = multiplicative_expr,
                    { ("+" | "-"), multiplicative_expr } ;
multiplicative_expr = unary_expr, { ("*" | "/"), unary_expr } ;
unary_expr        = [ "!" | "-" ], postfix_expr ;
postfix_expr      = primary_expr, { member_suffix | index_suffix | call_suffix
                    | optional_member_suffix } ;
member_suffix     = ".", identifier ;
optional_member_suffix = "?.", identifier ;
index_suffix      = "[", expr, "]" ;
call_suffix       = argument_list ;

primary_expr      = literal | qualified_name | list_expr | record_expr
                  | comprehension_expr | "(", expr, ")" ;
list_expr         = "[", [ expr, { ",", expr }, [ "," ] ], "]" ;
record_expr       = "(", named_argument, { ",", named_argument },
                    [ "," ], ")" ;
comprehension_expr = "[", expr, "for", pattern, "in", expr,
                     [ "if", expr ], "]" ;
argument_list     = "(", [ argument, { ",", argument }, [ "," ] ], ")" ;
argument          = expr | named_argument ;
named_argument    = identifier, ":", expr ;
parameter_list    = "(", [ parameter, { ",", parameter }, [ "," ] ], ")" ;
parameter         = identifier, ":", type_expr, [ "=", expr ] ;
pattern           = "_" | "none" | literal | qualified_name | identifier
                  | "(", identifier, ",", identifier, ")" ;
```

### 4.4 Type EBNF

```ebnf
type_expr         = scalar_type | qualified_name | option_type | list_type
                  | dict_type | data_table_type | record_type
                  | content_type ;
scalar_type       = "bool" | "int" | "decimal" | "string" | "length"
                  | "color" | "date" | "datetime" | "uuid" ;
option_type       = "option", "<", type_expr, ">" ;
list_type         = "list", "<", type_expr, ">" ;
dict_type         = "dict", "<", type_expr, ",", type_expr, ">" ;
data_table_type   = "data_table", "<", type_expr, ">" ;
record_type       = "{", type_field, { ",", type_field }, [ "," ], "}" ;
type_field        = identifier, ":", type_expr ;
content_type      = "inline" | "blocks" | "style_ref" | "asset"
                  | "range" | "xml_data" ;
style_kind        = "paragraph" | "character" | "table" | "numbering" ;
```

### 4.5 Surface sugar 的唯一展开

| Surface | Core |
|---|---|
| `# T` | `heading(level: 1) [T]` |
| `## T` | `heading(level: 2) [T]` |
| 连续 `- item` | `list(kind: unordered) { item [item] }` |
| 连续 `1. item` | `list(kind: ordered, start: 1) { item [item] }` |
| `**text**` | `span(weight: bold) [text]` |
| `*text*` | `span(emphasis: true) [text]` |
| `__text__` | `span(underline: single) [text]` |
| `^text^` | `span(baseline: superscript) [text]` |
| `~text~` | `span(baseline: subscript) [text]` |
| `~~text~~` | `span(strikethrough: true) [text]` |
| code span | `span(style: word.styles.code_char) [text]` |
| 连续 prose 行 | 单个 `paragraph`，源换行折叠为空格 |
| `a ?? b` | `match a { none => b, value => value }`，绑定名 hygienic |
| `a?.field` | `match a { none => none, value => value.field }` |
| `a..b` | `range(start: a, end: b, inclusive: false)` |
| `a..=b` | `range(start: a, end: b, inclusive: true)` |
| `component(args) { body }` | `component(args, body: blocks { body })` |
| 省略 document | `document { 顶层内容 }` |
| 省略 section | `section { document 内裸 blocks }` |
| table cell 的 scalar string | `text [scalar string]` |

语法糖只存在于 Surface AST；Core AST 不保留 Markdown 节点。每个展开节点记录 `sugar_origin`，后续诊断仍指向用户写的源片段。

### 4.6 Core 不变量

完成 desugar、resolve、typecheck 和 evaluate 后：

- typed Core 与 HIR 中没有 params、host value、expression、interpolation、condition、loop binding、未解析名称、模块别名、语法糖或 source spelling。
- 所有 style、symbol、asset、store、field 引用均为 typed ID。
- 所有单位、enum、option 和 range 均已类型检查。
- Word 动态域保留为 FieldIntent，不被 evaluator 替换为文本。
- unsafe site 进入显式 conformance state 和 manifest。
- SourceSpan 与 provenance 可追溯到 Surface。

---

## 5. 静态语义与前端结构

### 5.1 CST、AST 与 Core

```rust
struct CstNode {
    kind: SyntaxKind,
    range: TextRange,
}

struct SurfaceNode {
    kind: SurfaceKind,
    span: SourceSpan,
    cst_origin: SyntaxNodePtr,
}

struct CoreNode {
    kind: CoreKind,
    span: SourceSpan,
    sugar_origin: Option<SourceSpan>,
}
```

- CST 保存全部 token、空白、注释、错误 token 和原行尾，是 formatter 唯一结构输入。
- parser 对错误产生 Error node 并同步到可靠边界，支持一次报告多个错误。
- Surface AST 保留作者级结构；Core AST 只有规范节点。
- byte offset 内部使用 UTF-8；CLI 和 LSP 通过 SourceMap 转换坐标。

### 5.2 名称解析

作用域：局部 block → component/fn → module → imported alias → prelude。

- import 只引入 alias，不污染当前模块。
- 所有调用为静态 qualified name；组件和函数不可动态选择。
- 同作用域重复绑定报错；nested shadowing 允许但 lint。
- `label`、caption 和 field ref 进入 SymbolTable。
- style 名进入 StyleCatalog；data_store 名进入 StoreCatalog。
- resolve 产物是 BindingId/StyleId/SymbolId/StoreId，不以字符串继续传递。

### 5.3 类型系统

【决策】静态、结构类型、局部推断；外部边界必须显式：

- params 字段必须标注类型。
- CSV 必须给 schema；JSON 可给 schema，未给时推断结果不能跨模块导出。
- fn 参数与返回值必须标注。
- component 参数与 inline/blocks 返回种类必须标注。
- type alias 是非递归结构别名，不是 nominal class。
- enum 是 nominal、封闭且可穷尽匹配。
- list 同质；record 字段静态；dict 键只允许 string/int/enum。
- 无用户泛型、trait、继承、overload 和隐式 coercion。

### 5.4 纯度和错误

- evaluator 没有 I/O、异常、线程、时钟、随机、环境变量和全局变异。
- params、data、asset 内容在 evaluator 前解析成不可变输入。
- builtin 必须登记 purity、complexity、budget counters、支持类型和 determinism contract。
- 除零、越界、溢出、none 插值、预算耗尽和 unsupported capability 都是 Diagnostic，不是 Rust panic。
- 编译存在 error 时不生成伪装成功的 artifact。

### 5.5 AST 到 HIR 的边界

| 输入 | 前端行为 | HIR 结果 |
|---|---|---|
| import | 加载静态模块 DAG | resolved binding |
| params/data | 宿主解析、schema 校验 | 不可变值 |
| let/fn/type/enum | 绑定、检查 | 前端定义，不直接进入正文 |
| component/if/match/for/comprehension | 预算求值 | 展开的文档意图 |
| style/theme/metadata | 构造 typed definition | 定义平面 |
| section/header/footer | 构造结构 | Section/Region |
| paragraph/table/figure/inline | 构造语义节点 | HIR blocks/inlines |
| label/caption/ref | 注册与解析 | SymbolId/FieldIntent |
| word namespace | 不执行 | FieldIntent |
| content_control/data_store | 解析绑定 | SDT/CustomDataStore |
| revision range | 校验 kind/author/date、内容与 story 边界 | typed RevisionId/RevisionRange |
| unsafe.ooxml | 校验最低不变量 | UncheckedRequest |

---

## 6. Formatter、linter 与 LSP

### 6.1 共享前端

```text
SourceText
  -> lexer/parser -> lossless CST
  -> Surface AST -> Core AST -> resolved model
       |                |              |
       |                |              +-- linter
       |                +-- compiler + LSP semantic features
       +-- formatter + syntax diagnostics
```

同一 Diagnostic 模型服务 CLI、LSP 与 JSON；禁止 LSP 重写一套类型检查。

### 6.2 Formatter

【决策】v1 必须有 formatter，因为无前缀混合语法依赖稳定缩进、括号和内容边界。

- formatter 消费 CST，输出 source text。
- 幂等：`F(F(x)) = F(x)`。
- 语义保持：format 前后 parse 得到等价 Core AST。
- 格式化声明、参数、逗号、缩进、brace、match arm 和空行。
- 不重排 prose，不自动 wrap prose，不改变 string/xml literal 内容。
- 语法损坏时只格式化可靠 CST 节点，Error node 原样输出。
- 提供 whole-file、range 和 check 模式。

### 6.3 Linter

编译器错误负责正确性；linter 只负责可关闭的约定和质量建议。

建议规则：

| 规则 | 默认级别 |
|---|---|
| image/figure 缺 alt | warning |
| heading level 跳变 | warning |
| 未使用 style、symbol、data、import | warning |
| nested shadowing | suggestion |
| 过度直接格式化而不使用 style | suggestion |
| target profile 必然 fallback 或丢失 | warning |
| external hyperlink | suggestion |
| unsafe.ooxml 使用 | warning |
| 导出 fn/component 缺文档注释 | suggestion |
| 名称不符合 snake_case/PascalCase | suggestion |

v1 可先把前四项作为 compiler warnings；独立可配置 linter 在 v2 交付。

### 6.4 LSP

【决策】长期必需，首条 DOCX 垂直切片不以完整 LSP 为前提。

- v1：文本同步、语法/静态语义诊断、关键字和 prelude completion、whole-file formatting。
- v2：semantic tokens、hover、definition、references、rename、document symbols、range formatting、code actions。
- v3：增量 CST、跨模块 rename、data schema completion、样式 effective property preview、受小预算的组件预览。

前端从第一天接受 cancellation token 和 budget。LSP position 使用 UTF-16 code units；内部 span 仍是 UTF-8 byte range。

---

## 7. rustc 风格友好诊断

### 7.1 设计原则

【事实】rustc 开发指南把诊断拆成 severity、错误码、独立可读的 message、primary/secondary span 与 label、note、help 和带 applicability 的 suggestion；primary label 即使在 IDE 中单独显示也应能解释问题 [源11]。

【决策】Word DSL 采用同样的信息结构，而不是只返回字符串错误：

1. **先说问题，再说修复**：主 message 不混入操作建议；修复放 help/fix。
2. **主 span 精确**：只标导致问题的最小源范围。
3. **次 span 解释因果**：重复定义、类型来源、import 来源、先前绑定均可跨文件标注。
4. **稳定错误码**：编译错误使用 `WD` + 四位数字；lint 使用可读名称。
5. **不倾倒内部术语**：默认说“样式未定义”，不说“StyleId resolution failed”。
6. **抑制级联**：Error CST node 下的名字/类型错误不重复报告；一个根因只发一组 related diagnostics。
7. **给可执行修复**：只有确认安全的 edit 标 MachineApplicable。
8. **中英文可本地化**：code、span 和 fix 稳定；message 使用 message key + typed args。

### 7.2 诊断数据模型

```rust
struct Diagnostic {
    code: DiagnosticCode,
    severity: Severity,
    stage: Stage,
    message: LocalizedMessage,
    primary: LabeledSpan,
    secondary: Vec<LabeledSpan>,
    notes: Vec<LocalizedMessage>,
    helps: Vec<LocalizedMessage>,
    fixes: Vec<Fix>,
    related: Vec<DiagnosticId>,
}

struct LabeledSpan {
    span: SourceSpan,
    label: LocalizedMessage,
}

struct Fix {
    title: LocalizedMessage,
    applicability: Applicability,
    edits: Vec<TextEdit>,
}

enum Applicability {
    MachineApplicable,
    MaybeIncorrect,
    HasPlaceholders,
    Unspecified,
}
```

错误码区间：

| 范围 | 阶段 | 例子 |
|---|---|---|
| WD1000–WD1999 | lexer/parser/desugar | unexpected token、missing delimiter |
| WD2000–WD2999 | name/module/type | unresolved name、type mismatch、cycle |
| WD3000–WD3999 | evaluate/budget | overflow、none interpolation、budget |
| WD4000–WD4999 | HIR/MIR capability | invalid style use、unsupported feature |
| WD5000–WD5999 | LIR/OPC/XML | dangling relationship、invalid part URI |
| WD6000–WD6999 | emit/validation | schema failure、unchecked policy |

错误定义应集中注册，并生成错误码索引；禁止在 pass 中临时拼接无 code 的 error。

### 7.3 CLI 示例

```text
error[WD2201]: 找不到样式 `heading_two`
  --> report.wdoc:28:20
   |
28 | paragraph(style: heading_two) [摘要]
   |                  ^^^^^^^^^^^ 此处引用的样式未定义
   |
  ::: styles.wdoc:14:1
   |
14 | style heading_2: paragraph {
   | -------------------------- 名称最接近的公开样式定义在这里
   |
   = help: 将 `heading_two` 改为 `styles.heading_2`
   = note: `styles.wdoc` 通过别名 `styles` 导入
```

对应 fix：替换 `report.wdoc` 的 `heading_two` 为 `styles.heading_2`；只有 edit 范围和目标绑定唯一时才是 MachineApplicable。

### 7.4 解析恢复与级联控制

- parser 在 `}`、`]`、`)`、空行、声明关键字和 section/document 边界同步。
- 缺失 delimiter 插入 synthetic token，但 CST 标记 missing，不伪造 source bytes。
- 每文件默认最多 50 个 error；达到上限发一个 `WD1099` 汇总。
- 语法错误覆盖的 Core subtree 不跑 name/type pass。
- import cycle 报一条主诊断，并按顺序列出环上的每条 import span。
- type mismatch 显示 expected 的来源和 actual 的来源，不重复发 unresolved dependent errors。

### 7.5 输出通道

- CLI：rustc 风格 terminal renderer，支持 `--color auto|always|never`。
- JSON：稳定 schema，含 UTF-8 byte range、line/column、fix 和 related code。
- LSP：映射 Diagnostic、relatedInformation、tags 和 CodeAction；坐标转换为 UTF-16。
- SARIF：长期可选，用于 CI 与安全扫描。
- terminal 列宽用 Unicode display width；tab stop 固定；源中的 bidi control 和不可见控制字符必须可见化或转义，不能污染终端布局。

当前 CLI 与工具链（v0.28）提供 `word-dsl` 二进制：

```text
word-dsl [OPTIONS] <INPUT>                          # 默认编译（向后兼容）
word-dsl build [OPTIONS] <INPUT>                    # 编译生成 DOCX
word-dsl check [OPTIONS] <INPUT>                    # 完整管线校验（不生成 DOCX）
word-dsl fmt [--check|--stdout|--stdin] [FILES...]  # 无损 CST 格式化
word-dsl lsp                                        # 启动 stdio LSP 服务端

-o, --output <FILE>          输出 DOCX；默认把 INPUT 的扩展名替换为 .docx
    --asset-root <DIR>       图片资源根目录；默认使用 INPUT 所在目录
    --params <FILE>          JSON object 参数文件
    --color <MODE>           auto、always 或 never
    --format <human|json>    human 终端片段或 schema_version=1 JSON 报告（含字节/行列/UTF-16 范围）
```

CLI 读取 UTF-8 DSL 文件，以输入文件目录解析相对图片路径，并在输出目录内先生成临时文件；只有编译和同步都成功后才替换目标 DOCX（`fmt` 原地格式化同样采用原子临时文件替换）。源码诊断返回退出码 1，且不会截断已有目标文件；参数错误由命令行解析器返回退出码 2。`LspServer` 直接复用真实 `Compiler::check_for_editor`（为缺失必填 `params` 合成确定性占位值）与无损 CST `Formatter`，提供实时诊断、整文件格式化、上下文补全、文档符号大纲、悬停提示与跳转定义。核心 `Compiler`、`Formatter` 与 `DiagnosticReport` 仍保持纯库 API，不读取环境变量、不打印、不退出进程。

---

## 8. Rust 库选型

> 观察日期：2026-08-25。版本只记录本次调研看到的最新 docs.rs 文档；落地时用 Cargo.lock 固定并做最小可行性 spike。

### 8.1 Parse 与前端

#### 推荐组合

| 职责 | 选择 | 理由 |
|---|---|---|
| lossless CST | `rowan` 0.17 | 官方定位就是 generic lossless syntax tree；immutable green tree、typed AST facade、token-at-offset 适合 formatter/LSP [源12] |
| byte range | `text-size` 1.1 | 紧凑、typed TextSize/TextRange；与 rowan 模型契合 [源19] |
| identifier | `unicode-ident` 1.0 | 直接实现 UAX #31 XID 判断 [源19] |
| NFC | `unicode-normalization` 0.1 | UAX #15 composition/decomposition [源19] |
| parser | 手写 event-based recursive descent + Pratt expression parser | 无前缀 markup/code 混合需要 mode、lookahead、错误恢复和精确 CST 控制 |
| CLI snippets | `annotate-snippets` 0.12 | 格式化带高亮 source snippets，并提供控制字符规范化 [源14] |
| LSP transport | `lsp-server` 0.10 + `lsp-types` 0.97 | 前者只负责 handshake/message，dispatch 与 cancellation 由项目掌控；后者是协议 types [源10][源13] |

推荐 parser 架构：

```text
mode-aware lexer
  -> lossless tokens including trivia
  -> event parser
  -> rowan GreenNodeBuilder
  -> typed CST facade
  -> Surface AST lowering
```

为什么不把 parser combinator 作为主干：

- `chumsky` 0.13 强项是 expressive parser 和 error recovery，适合原型或独立 expression grammar；但 lossless trivia、synthetic missing token、mixed markup mode 和 rowan event stream 仍需自建桥接 [源13]。
- `winnow` 1.0 是稳定、快速的 parser combinator，适合 CSV option、field mini-language 或独立文本格式；它不替代本项目 CST/event architecture [源13]。
- `logos` 0.16 能快速生成 lexer，但本 DSL 的 token 含义依赖 markup/expression/content mode。可在 spike 中验证 expression 子 lexer，不作为先验硬依赖 [源13]。
- grammar generator 对无前缀 prose lookahead、error node 和 formatter fidelity 的控制不如手写 parser 直接。

#### 增量与 LSP

`salsa` 0.28 是 on-demand incremental computation framework，官方仍标 experimental [源15]。v1 不引入；先让阶段 API 纯、输入显式、结果可缓存。只有 profile 证明整文件重算成为瓶颈，再把 parse/module graph/resolve/type queries 放入 salsa。

### 8.2 IR 建模

【决策】没有合适的通用 crate 能“生成项目专属 HIR/MIR/LIR”。核心应是普通 Rust enum/struct/newtype；库只提供容器和算法。

| 需要 | 选择 | 决策 |
|---|---|---|
| append-only arena | 小型自有 `Arena<Id,T>`，或内部封装 `la-arena` 0.3 | IR stage 构建后不可删除；dense Vec 最省，typed ID 必须按 domain newtype |
| 可删除稳定 key | `slotmap` 1.1 | 不用于默认 IR；只有未来交互式可变编辑模型确实需要删除时考虑 |
| 有序 map/set | `indexmap` 2.14 | 仅用于“插入顺序是语义”的表；其他 map 使用 BTreeMap 或在边界排序 |
| 图算法 | `petgraph` 0.8 | 临时执行 cycle、toposort、SCC；NodeIndex 不进入公开 IR |
| debug snapshot | `serde` 1.0 | feature-gated 调试/fixture/manifest；不让 serde shape 反向定义语义模型 |
| string interning | `string-interner` 0.20 | 只在内存 profile 证明需要时加入；Source spelling 仍由 CST 拥有 |

推荐 typed arena：

```rust
struct ParagraphId(u32);
struct StyleId(u32);
struct PartId(u32);

struct Arena<I, T> {
    values: Vec<T>,
    marker: std::marker::PhantomData<fn(I) -> I>,
}
```

每个 domain 暴露专用 insert/get API，拒绝裸 u32。不要用同一个通用 ID 跨 AST/HIR/MIR/LIR；不要把 petgraph、slotmap 或第三方 SDK 的 index 泄漏到模块接口。

### 8.3 DOCX 生成

#### 调研结论

| 库 | 观察到的能力 | 风险 | 本项目定位 |
|---|---|---|---|
| `ooxmlsdk` 0.13 | generated schema types、typed package parts、OPC、relationships、MCE、validator、create/read/write/round-trip；兼容矩阵覆盖大量 Word 特性 [源16] | pre-1.0；validator 窄于读写；unknown DOM editing 未开放；仓库 XSD 目录本次只观察到 Transitional，没有 Strict schema [源16] | dev oracle、差分验证、可评估 Transitional backend；不拥有 HIR |
| `docx-rs` 0.4 | 高层读写、段落、表格、图片、页眉页脚、样式、编号、批注、脚注、修订、TOC、SDT、custom XML [源17] | 官方明确 support not exhaustive；已有一套高层文档模型 | 原型或兼容对照，不作核心 emitter |
| `rdocx` 0.7 docs | Python-docx 风格高层 API，读写、段落、表、样式；仓库还展示 PDF/HTML/Markdown 等快速演进能力 [源17] | API 与发布版本快速变化；布局引擎超出本项目范围；第二套 IR | 不作核心依赖 |
| `office_oxide` 0.1 | DOCX read/write/edit，覆盖常见 paragraph/table/style/header/image [源17] | 0.1 阶段，完整 OOXML/Strict/扩展覆盖未证实 | 观察，不采用 |
| `quick-xml` 0.42 | streaming Reader/Writer、namespace reader、可控 event emission [源18] | 不提供 OOXML schema、OPC 或语义验证 | **生产 XML emitter** |
| `zip` 8.6 | ZipArchive/ZipWriter、stream writing、compression options [源18] | 确定性元数据和顺序需项目自己固定 | **生产 OPC container** |

#### 生产选择

【决策】使用：

```text
LIR PackagePlan
  -> project-owned PartGraph/RelationshipGraph/ContentTypeMap
  -> project-owned OOXML serializers
  -> quick-xml Writer
  -> deterministic zip ZipWriter
  -> DOCX
```

理由：

1. 高层 DOCX crate 会在 MIR/LIR 与 XML 之间再引入一套文档对象模型，造成重复语义和能力丢失。
2. 本项目需要 StrictCore、WordTransitional、Word365Ext、unsafe typed holes、精确 namespace/attribute/order 和确定 ZIP；这些必须由 LIR profile 决定。
3. `quick-xml`/`zip` 足够低层，不与 HIR/MIR 争夺所有权。
4. SchemaCatalog 与 serializer 可从官方 XSD/元数据生成，避免手写 1,600 个标签，同时保持项目自己的 profile 和诊断。

`ooxmlsdk` 的推荐用法：

- 作为 dev-dependency 打开本项目产物，运行其 package/schema validator。
- 对 Transitional fixture 做 create/save/reopen 差分。
- 研究其 generated schema 与 relationship API，避免重复踩 OPC/MCE 坑。
- 如果未来 Strict、确定性序列化、unknown/raw escape 和 API stability 全部通过 spike，再评估把 LIR lowering 直接落到其 typed schema；在出现第二个真实 backend 前不创建公共 backend trait。

#### deterministic ZIP 要求

`zip` 不会替项目自动保证字节稳定。emitter 必须固定：

- part lexical order 与 relationship lexical order；
- DOS timestamp 或项目规定的固定 timestamp；
- Unix permission、compression method/level、extra field、comment；
- `[Content_Types].xml` 与 `.rels` 的输出顺序；
- XML declaration、namespace prefix、属性顺序、空元素形式；
- crate version 和 feature set。

### 8.4 建议 Cargo 边界

```text
crates/
  word-dsl-syntax      # rowan CST, lexer, parser, formatter facade
  word-dsl-semantic    # Surface/Core AST, resolve, types, evaluator
  word-ir              # HIR/MIR/LIR and typed IDs
  word-ooxml           # SchemaCatalog, quick-xml serializers, OPC rules
  word-docx            # zip packaging and public generate API
  word-diagnostics     # diagnostic model + CLI/LSP/JSON adapters
  word-lsp             # lsp-server integration; later milestone
```

依赖方向只能向下；`word-ir` 不依赖 parser、LSP、DOCX 高层 crate 或 terminal renderer。

---

## 9. 拒绝项与开放风险

### 9.1 v1 明确拒绝

| 特性 | 原因 |
|---|---|
| 指令前缀符号 | 用户反馈可读性差；上下文 + 完整调用形状足够消歧 |
| `while`、do-while | 无静态迭代边界 |
| direct/indirect recursion | 破坏静态调用 DAG |
| lambda/一等函数/高阶用户函数 | 使调用图与成本分析复杂；comprehension 和 audited builtin 已覆盖常见变换 |
| 赋值、mutable list/dict、append | 破坏引用透明和增量缓存 |
| break/continue | v1 用 filter/take；保持结构化控制流 |
| exception/try/catch | 用户输入错误走 Diagnostic，不进入 DSL 控制流 |
| const | 所有 let 都不可变；第二个不可变绑定关键字无价值 |
| binary float | 金额、尺寸和确定性需要 exact decimal/rational |
| 动态 import、glob、网络 import | 模块图和输入集必须静态 |
| 任意 host function | 无法保证纯度、终止、成本和跨平台一致 |
| user macro、AST macro、reflection | 破坏单一 Core 展开和工具链可预测性 |
| class、继承、trait、用户泛型 | 文档配置不需要通用 OO 系统 |
| implicit conversion | 隐藏 locale、精度、option 和 style 错误 |
| string indexing/slicing | UTF-8 scalar/grapheme 语义不值得进入 v1 |
| block comment | 与 prose/content mode 的恢复边界差 |
| XML external entity/DTD | 安全和确定性风险 |
| DSL 布局/分页引擎 | 分页属于 Word；项目不复制 Word layout engine |
| 高层 DOCX crate 作为核心 IR | 形成第二套文档语义模型 |

### 9.2 风险与缓解

1. **无前缀关键字与 prose 冲突**：仅在完整 syntactic shape 匹配时识别；提供行首反斜线 escape；parser 必须有 golden/fuzz tests。
2. **无递归限制树模板**：宿主扁平化或 `tree.flatten`；仍受深度和节点预算。
3. **formatter 破坏 prose**：v1 不 wrap/reflow prose；Core AST 等价和幂等属性测试。
4. **字段初始显示为空**：v1 不伪造 cached result；dirty + updateFields，并在 Word 验收环境测试。
5. **CSV/JSON schema 演进**：字段引用由 resolved model 跟踪，rename 和 unresolved 诊断必须跨文件。
6. **Strict 覆盖成本高**：SchemaCatalog 同时由 Strict/Transitional 官方 XSD 生成；不能把只支持 Transitional 的第三方 SDK 当唯一事实来源。
7. **第三方 crate pre-1.0/API 漂移**：外部库隔离在窄模块，Cargo.lock 固定；升级跑 corpus 与字节 fixture。
8. **错误过多淹没作者**：根因分组、级联抑制、每文件 cap、related diagnostics。
9. **LSP 预览卡顿**：独立小预算、取消令牌，不在诊断请求中执行完整 DOCX emit。
10. **unsafe 逐渐成为常态**：manifest、默认拒绝 emit、linter warning、每个 site 必填 reason。

---

## 10. 分阶段交付

### v1：第一个真实垂直切片

- lexer、lossless CST、Surface/Core AST、source spans。
- 无前缀声明、prose、heading/list/inline sugar。
- params、let、if、match、有限 for、comprehension、非递归 fn/component。
- paragraph、heading、style、section、table、image、page number、TOC 的最小 HIR lowering。
- rustc 风格 CLI diagnostics 和 JSON diagnostics。
- 结构 formatter。
- quick-xml + zip Transitional DOCX emitter。
- Word/LibreOffice 打开验证与 OOXML package/schema 验证。

### v2：可用语言工具链

- 完整类型/enum/type alias/data schema。
- content control、custom XML、ref/caption、footnote/endnote。
- LSP diagnostics/completion/hover/definition/references/rename/code actions。
- linter 配置与 accessibility rules。
- StrictCore serializer 与 profile conformance matrix。
- ooxmlsdk 差分测试集成。

### v3：长尾与 round-trip 基础

- Word365 extensions、MCE、charts/diagram/math 的 typed lowering。
- unsafe typed holes 与审计 manifest。
- imported opaque part preservation。
- 增量前端；只有 profile 证明需要时引入 salsa。
- round-trip parser 从 OPC/LIR 开始，不虚构 OOXML 到高层 DSL 的无损逆变换。

---

## 11. 一手来源

1. **Starlark Language Specification**：https://github.com/bazelbuild/starlark/blob/master/spec.md
2. **Common Expression Language**：https://github.com/google/cel-spec ，语言定义：https://github.com/google/cel-spec/blob/master/doc/langdef.md
3. **Dhall 官方仓库与无递归说明**：https://github.com/dhall-lang/dhall-lang ，https://docs.dhall-lang.org/howtos/How-to-translate-recursive-code-to-Dhall.html
4. **CUE 官方 issue #1950（递归与 Turing incomplete）**：https://github.com/cue-lang/cue/issues/1950
5. **Typst Scripting 官方文档**：https://typst.app/docs/reference/scripting/
6. **Jinja 官方模板文档**：https://jinja.palletsprojects.com/en/stable/templates/
7. **Mustache 官方 specification**：https://github.com/mustache/spec
8. **Nix Language 官方手册**：https://nix.dev/manual/nix/latest/language/
9. **Meyer & Ritchie, The Complexity of Loop Programs（1967）**：https://doi.org/10.1145/800196.806014
10. **Language Server Protocol 3.17**：https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/ ；Rust `lsp-server`：https://docs.rs/lsp-server/latest/lsp_server/ ；`lsp-types`：https://docs.rs/lsp-types/latest/lsp_types/
11. **Rust Compiler Development Guide：Errors and lints / Diagnostic structs / Error codes**：https://rustc-dev-guide.rust-lang.org/diagnostics.html ，https://rustc-dev-guide.rust-lang.org/diagnostics/diagnostic-structs.html ，https://rustc-dev-guide.rust-lang.org/diagnostics/error-codes.html
12. **rowan 官方 rustdoc**：https://docs.rs/rowan/latest/rowan/
13. **Rust parser 与 LSP 库官方 rustdoc**：https://docs.rs/chumsky/latest/chumsky/ ，https://docs.rs/winnow/latest/winnow/ ，https://docs.rs/logos/latest/logos/ ，https://docs.rs/lsp-server/latest/lsp_server/
14. **Rust 诊断库官方 rustdoc**：https://docs.rs/annotate-snippets/latest/annotate_snippets/ ，https://docs.rs/codespan-reporting/latest/codespan_reporting/ ，https://docs.rs/miette/latest/miette/ ，https://docs.rs/ariadne/latest/ariadne/
15. **Rust IR 辅助库官方 rustdoc**：https://docs.rs/la-arena/latest/la_arena/ ，https://docs.rs/slotmap/latest/slotmap/ ，https://docs.rs/indexmap/latest/indexmap/ ，https://docs.rs/petgraph/latest/petgraph/ ，https://docs.rs/serde/latest/serde/ ，https://docs.rs/salsa/latest/salsa/ ，https://docs.rs/string-interner/latest/string_interner/
16. **ooxmlsdk 一手资料**：https://docs.rs/ooxmlsdk/latest/ooxmlsdk/ ，https://github.com/KaiserY/ooxmlsdk ，https://github.com/KaiserY/ooxmlsdk/blob/main/COMPATIBILITY.md ，Transitional XSD 目录：https://github.com/KaiserY/ooxmlsdk/tree/main/schemas/OfficeOpenXML-XMLSchema-Transitional
17. **Rust 高层 DOCX 库一手资料**：https://github.com/bokuweb/docx-rs ，https://docs.rs/docx-rs/latest/docx_rs/ ，https://github.com/tensorbee/rdocx ，https://docs.rs/rdocx/latest/rdocx/ ，https://docs.rs/office_oxide/latest/office_oxide/docx/
18. **低层 XML/ZIP 官方 rustdoc**：https://docs.rs/quick-xml/latest/quick_xml/ ，https://docs.rs/zip/latest/zip/
19. **Unicode 与源码文本**：UAX #31 https://unicode.org/reports/tr31/ ，UAX #15 https://unicode.org/reports/tr15/ ，https://docs.rs/unicode-ident/latest/unicode_ident/ ，https://docs.rs/unicode-normalization/latest/unicode_normalization/ ，https://docs.rs/unicode-width/latest/unicode_width/ ，https://docs.rs/text-size/latest/text_size/
20. **ECMA-376 Office Open XML 标准页**：https://ecma-international.org/publications-and-standards/standards/ecma-376/
