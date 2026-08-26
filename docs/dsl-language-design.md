# Word DSL 语言设计（语言基线）

> 状态：语言基线；语义、终止模型、诊断模型与 Rust 技术选型已收敛  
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

作者主要书写正文；声明、控制流和 Word 构造器使用普通关键字与调用语法。语言**不使用指令前缀符号**。插值只有 `{{ expression }}` 一种形式。

示意：

```text
params {
  customer: string
  show_appendix: bool = false
}

section(page: (size: a4, margin: 25mm)) {
  # {{ params.customer }} 季度报告

  if params.show_appendix {
    ## 附录
    word.toc(levels: 1..=2)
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

### 3.1 无前缀语法的判定规则

【决策】普通关键字替代指令前缀。解析器依赖上下文和完整形状，不靠首字符 sigil：

- 顶层声明以保留关键字开头：`import`、`params`、`metadata`、`theme`、`type`、`enum`、`style`、`data`、`data_store`、`let`、`fn`、`component`、`document`。
- markup 控制块以 `if`、`match`、`for` 开头并要求完整语法和 `{`。
- 构造器或组件调用要求限定名后紧跟 `(`、`[` 或 `{`；不满足完整形状的行仍是 prose。
- `# ` 至 `###### ` 是标题；`- ` 和有序编号是列表。
- 插值只有 `{{ expression }}`。
- 如果正文必须逐字以一条完整构造器形状开头，在首个非空白字符前写反斜线；反斜线只取消该行一次语法识别。

例：

```text
paragraph [这是显式段落。]

\paragraph [这一整行作为普通文字输出。]

for sale in 2026 is ordinary prose because it has no opening brace.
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
| auto | `auto` | 只用于允许自动值的属性 |

### 3.5 顶层声明

```text
import "lib/format.wdoc" as format

params {
  quarter: int
  customer: string
  show_appendix: bool = false
}

metadata {
  title: "季度销售报告"
  author: ["销售部", "财务部"]
  language: "zh-CN"
}

theme {
  primary: #1F4E79
  fonts: (major: "Aptos Display", minor: "Source Han Sans SC")
}

type Sale = {
  region: string,
  amount: decimal,
  growth: decimal,
}

enum Trend { up, flat, down }

data sales: data_table<Sale> = csv("data/sales.csv", schema: Sale)

let threshold = 1000.00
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
style heading_1: paragraph {
  based_on: word.styles.normal
  font: (
    family: theme.fonts.major,
    size: 18pt,
    bold: true,
  )
  color: theme.primary
  spacing: (before: 12pt, after: 6pt)
  keep_with_next: true
}

style code_char: character {
  font: (family: "Cascadia Mono", size: 10pt)
}
```

- style 是持久化 Word StyleCatalog 条目，不是临时 CSS rule。
- `based_on`、`next`、`link` 和使用处必须是 `style_ref`，不能用任意字符串。
- `word.styles.normal` 等 prelude 名称映射稳定内建 StyleId，不依赖本地化显示名。
- 主题槽保持符号引用到 HIR/MIR；不得在 DSL 求值时提前替换为 RGB 或字体名。
- 属性使用 schema，不接受 string bag；属性对目标节点无效时报类型诊断。
- metadata 值可以引用 params，但不可引用文档动态域。

当前 v0.8 theme/paragraph-style 垂直切片采用严格窄面：

- 顶层可有零或一个 `theme`。当前 schema 要求且只接受 `primary: #RRGGBB` 与 `fonts: (major: "...", minor: "...")`；字体名必须非空。文本色固定为黑色，其余 DrawingML theme 色槽由 emitter 写入稳定默认值。
- `style <name>: paragraph { ... }` 创建持久化段落样式；名称必须唯一。`character`、`table`、`numbering` style kind 仍返回 `UnsupportedStyleKind`，不静默降级。
- 段落样式当前支持 `based_on`、`font`、`color`、`alignment`、`spacing`、`keep_with_next`、`keep_together`。`based_on` 省略时或显式写出时都只能是 `word.styles.normal`；自定义继承、`next`、`link` 与 effective-properties cache 尚未开放。
- `font` 支持 literal family、`theme.fonts.major`、`theme.fonts.minor`、正数 `pt` size、`bold`、`italic`、`underline`、`baseline`、`strikethrough` 与 `emphasis_mark`。`underline` 接受 `none|single|words|double|thick|dotted|dotted_heavy|dash|dashed_heavy|dash_long|dash_long_heavy|dot_dash|dash_dot_heavy|dot_dot_dash|dash_dot_dot_heavy|wave|wavy_heavy|wavy_double`；`baseline` 接受 `normal|superscript|subscript`；`emphasis_mark` 接受 `none|dot|comma|circle|under_dot`。`color` 支持 literal `#RRGGBB` 或有顶层 theme 时的 `theme.primary`；`alignment` 为 `left|center|right|justified`；spacing 的 `before`/`after` 为正绝对长度。
- `paragraph(style: styles.<name>)` 解析为 typed `ParagraphStyleId`；未知样式在 package 生成前返回 `UnknownStyle`。heading 仍使用稳定的内建 Heading style，不被同名自定义 style 覆盖。
- theme font/color 引用跨 Core/HIR/MIR 保持符号意图，直到 LIR/OOXML 才映射为 DrawingML theme slots。自定义样式按声明顺序获得稳定、不依赖本地化的 `DslParagraph<N>` Word style ID。
- 仅在需要时生成 `word/theme/theme1.xml` 与 `word/styles.xml`，同时补齐 content type 和 main-document relationship；无 theme、无 heading、无自定义 style 的既有最小包保持不变。
- 重复声明、重复属性、未知属性、非法值、缺失 theme 的 theme reference 和未知 style reference 都产生稳定诊断，并保持“错误输入不写任何 DOCX 字节”。


当前 v0.9 direct paragraph-formatting 垂直切片把显式段落的格式参数定义为：

```text
paragraph(
  style: styles.body,
  alignment: justified,
  indentation: (start: 24pt, end: 12pt, first_line: 18pt),
  spacing: (before: 6pt, after: 9pt, line: (multiple: 1.5)),
  keep_with_next: false,
  keep_together: true,
  widow_control: false,
  page_break_before: true,
  tabs: [
    (position: 1in),
    (position: 2in, alignment: center, leader: dot),
  ],
) [正文]
```

- `alignment` 接受 `left|center|right|justified`。直接格式与 `style` 可同时出现；`false` 也是显式级联值，不能因值为假而丢弃。
- `indentation` 接受 `start`、`end`、`first_line`、`hanging` 的任意子集；值为严格大于零且可表示为 twips 的 `pt|mm|cm|in` 绝对长度。`first_line` 与 `hanging` 互斥。
- `spacing` 接受正绝对长度 `before`/`after`，以及可选的 `line`。`line` 必须恰有一个规则：`(multiple: <正数>)`、`(exact: <正长度>)` 或 `(at_least: <正长度>)`；multiple 使用每行 240 单位的 Word 语义并执行确定性四舍五入。
- `keep_with_next`、`keep_together`、`widow_control`、`page_break_before` 只接受 `true|false`，并保持三态意图：省略、显式开、显式关。
- `tabs` 是 tab-stop record 列表。`position` 必填；`alignment` 默认为 `start`，可选 `start|center|end|decimal|bar|clear`；`leader` 默认为 `none`，可选 `none|dot|hyphen|underscore|heavy|middle_dot`。位置按换算后的 twips 规范化为升序；同一物理位置重复时报错。
- Core/HIR 保留 typed 长度、枚举和级联意图；MIR 才把长度与倍数行距合法化为 Word 单位；LIR emitter 按 `CT_PPr` 顺序生成 `keepNext`、`keepLines`、`pageBreakBefore`、`widowControl`、`tabs`、`spacing`、`ind`、`jc`。不含段落直接格式时不生成空 `w:pPr`。
- 重复参数返回 `DuplicateParagraphArgument`，值形状或值域错误返回 `InvalidParagraphArgument`，未开放参数返回 `UnsupportedParagraphArgument`；任一错误都发生在 emission 前且输出保持为空。
- 本切片尚未开放边框、底纹、contextual spacing、mirror indents、字符单位缩进、负缩进、分散对齐、文本方向和段落级 run properties；不得静默近似为已支持属性。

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

Word custom XML：

```text
data_store project {
  item_id: uuid"B0E1F2A3-4C5D-4E6F-8A9B-0C1D2E3F4A5B"
  xml: xml"""
    <project>
      <customer>{{ params.customer }}</customer>
    </project>
  """
}
```

边界：

- params/data 可参与 DSL 的 `if`、`for` 和函数计算。
- data_store 在生成时解析、插值并持久化，但不能反向作为 DSL 控制流输入；SDT 可在 Word 中绑定它。
- 邮件合并的数据源属于独立的 Word 运行期机制，不等同于 data_store。
- `xml"""` 必须是 well-formed XML 1.0；拒绝 DTD、entity declaration、external entity 和 URI resolution。
- XML 插值只产生转义后的 text 或 attribute scalar；不能动态生成 QName、元素结构或原始 markup。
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

- markup 中的 if/match 分支是 block sequence；表达式中的分支是单个 expression。
- enum match 必须覆盖全部 variant，或使用 `_`。
- option match 可用 `none` 与绑定 pattern；其他开放值域必须有 `_`。
- for pattern 支持单名或固定元组解构；不支持 break/continue。
- filtering 使用 comprehension；提前截断使用审计过的 `take`。
- `tree.flatten(tree, order: depth_first)` 返回受预算限制的 `list<{ value, depth, path }>`；输入必须无环。

### 3.10 函数与组件

数据函数：

```text
fn trend_of(growth: decimal) -> Trend =
  if growth > 0.00 {
    Trend.up
  } else if growth == 0.00 {
    Trend.flat
  } else {
    Trend.down
  }
```

文档组件：

```text
component sales_line(row: Sale) -> blocks {
  paragraph [
    **{{ row.region }}**：{{ format.money(row.amount, currency: "CNY", locale: "zh-CN") }}
  ]
}

component badge(text: string) -> inline [
  span(style: code_char) [{{ text }}]
]
```

约束：

- fn 返回数据类型，函数体是单个纯表达式。
- component 返回 `inline` 或 `blocks`；组件体是相应 content grammar。
- fn/component 不是一等值：不能放入变量、list、record，不能作为参数或返回值。
- 调用目标静态解析，因此直接与互递归都能在编译期拒绝。
- 默认参数允许，但默认值只能引用更早的 params、let、import 和纯 builtin。
- 没有 variadic、方法重载、泛型函数和用户 trait。
- 尾部 content 参数允许作为 surface sugar；其 Core 展开是显式 `body:` 参数。

### 3.11 文档结构与构造器

顶层无 document 时，所有 section 构成隐式 document。无 section 的正文进入隐式默认 section。

```text
document(compatibility: word_365) {
  section(
    page: (size: a4, margin: 25mm),
    columns: 1,
  ) {
    header(first: false) {
      paragraph [页眉]
    }

    paragraph(style: word.styles.normal) [正文]
  }
}
```

核心构造器：

| 构造器 | 主要参数 | HIR 意图 |
|---|---|---|
| `document` | compatibility、defaults | DocumentIntent |
| `section` | page、columns、break、regions | Section |
| `header`、`footer` | first、even、default | HeaderFooterCatalog |
| `paragraph` | style、role、properties | Paragraph |
| `heading` | level、style | Heading paragraph |
| `list`、`item` | kind、start、level、style | ListBlock/ListItem |
| `table` | columns、header、rows、style、caption | Table |
| `figure` | caption、alt、placement | Figure |
| `image` | source、size、alt、placement | Asset intent |
| `link` | url、tooltip | Hyperlink |
| `label` | name、kind | Symbol |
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
- v0.10 当时只接受正的 `pt`/`mm`/`cm`/`in` 固定列宽和 string cell content；v0.11 在不改变 span 语义的前提下开放复杂宽度。嵌套 block、cell style、边框与底纹仍未开放。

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



当前 v0.7 section 垂直切片采用严格窄面：

- 文件可直接包含一个或多个 `section { ... }`，也可把它们放在显式 `document { ... }` 中；同一 document 不允许同时出现 unscoped body block 和显式 section，避免隐式边界猜测。
- `section` 当前只接受可选的 `page` 与 `columns` 参数，均不可重复；未知参数在 emission 前返回稳定诊断。
- `page` 只接受 `(size: a4, margin: <length>)`；两个字段都必填且不可重复。`margin` 是四边统一、严格大于零的 `pt`/`mm`/`cm`/`in` 绝对长度。orientation、非 A4 纸型、四边独立边距、gutter、header/footer distance 和镜像边距尚未开放。
- `columns` 只接受 `1..=65535` 的整数字面量；当前只生成等宽栏，不开放栏间距、分隔线和逐栏宽度。
- 没有显式 section 时，正文仍进入 consumer-default 的隐式 section，并保持既有最小 DOCX 字节不变。显式 section 会形成 typed Core/HIR/MIR/LIR section plan；非末节写入该节末段落的 `w:pPr/w:sectPr` 并显式使用 `nextPage`，末节写入 `w:body/w:sectPr`。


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

paragraph [参见 {{ word.ref("sales_table") }}，位于第 {{ word.page_ref("sales_table") }} 页。]

paragraph [客户：{{ word.merge_field("CustomerName") }}]
```

| 调用 | HIR |
|---|---|
| `word.page_number()` | PageNumber |
| `word.page_count()` | PageCount |
| `word.date(format:)` | Date field |
| `word.ref(name)` | CrossReference |
| `word.page_ref(name)` | PageReference |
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

```text
content_control(
  kind: checkbox,
  alias: "同意条款",
  tag: "agree",
  binding: (store: project, xpath: "/project/agree"),
) [
  我同意
]

content_control(kind: plain_text, alias: "客户名") [
  {{ params.customer }}
]
```

SDT 属性进入 ContentControlProperties；binding 引用 StoreId 与 XPath。控件显示内容可由 DSL 生成，运行期绑定仍由 Word 决定。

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

  label("sales_table", kind: table)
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

  结尾。参见 {{ word.ref("sales_table") }}，位于第 {{ word.page_ref("sales_table") }} 页。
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
                  | strong_sugar | emphasis_sugar | underline_sugar
                  | superscript_sugar | subscript_sugar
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

- HIR 中没有 expression、未解析名称、模块别名、语法糖或 source spelling。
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

当前 v0.6 CLI narrow slice 提供 `word-dsl` 二进制：

```text
word-dsl [OPTIONS] <INPUT>

-o, --output <FILE>     输出 DOCX；默认把 INPUT 的扩展名替换为 .docx
    --asset-root <DIR>  图片资源根目录；默认使用 INPUT 所在目录
    --color <MODE>      auto、always 或 never
```

CLI 读取 UTF-8 DSL 文件，以输入文件目录解析相对图片路径，并在输出目录内先生成临时文件；只有编译和同步都成功后才替换目标 DOCX。源码诊断返回退出码 1、输出 rustc 风格 snippet，且不会截断已有目标文件；参数错误由命令行解析器返回退出码 2。CLI 仅负责 I/O 装配、终端渲染和进程退出，核心 `Compiler` 仍不读取环境变量、不打印、不退出进程。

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
