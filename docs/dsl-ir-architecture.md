# Word DSL / IR 分层架构设计

> 状态：架构基线；DSL 语法与语义在独立语言基线中定义  
> 适用项目：Rust 实现的高层 Word DSL、多层 IR 与 DOCX 生成器  
> 前置研究：[Word 与 OOXML 研究文档](./word-ooxml-research.md)  
> 语言基线：[Word DSL 语言设计](./dsl-language-design.md)  
> 具体模型：[Word DSL 具体 IR 与 OOXML 抽象设计](./ir-model-design.md)  
> Rust 规范：[Rust 编码规范](./rust-coding-guidelines.md)

## 1. 目标与非目标

### 1.1 目标

本设计建立一条从作者意图到 DOCX 包的单向编译管线：

```mermaid
flowchart LR
    DSL[DSL Source]
    CST[Lossless CST]
    SURFACE[Surface AST]
    FRONTEND[Pure Frontend: bind/type/evaluate/expand]
    CORE[Core AST]
    HIR[HIR: DocumentIntent]
    MIR[MIR: WordPlan]
    LIR[LIR: PackagePlan]
    DOCX[(DOCX)]

    DSL --> CST
    CST --> SURFACE
    SURFACE --> FRONTEND
    FRONTEND --> CORE
    CORE --> HIR
    HIR --> MIR
    MIR --> LIR
    LIR --> DOCX
```

设计必须满足：

1. 高层调用者只表达文档意图，不学习 OOXML 标签、关系和部件布局。
2. Word 特有的结构约束集中在中层，不泄漏到 DSL。
3. OPC、XML Schema、命名空间和关系图集中在底层。
4. 已知标准词表可以通过类型化低层接口完整表达。
5. 未知扩展可以显式进入 unchecked 通道，但不能破坏 XML、OPC 和 ZIP 的基础完整性。
6. 不支持的功能、降级和透传必须可观测，禁止静默丢弃。
7. create-new 与 round-trip-preserve 使用不同入口，不假装能够从任意 OOXML 恢复作者的高层意图。
8. 各层使用不同类型，由 lowering pass 消费上一层并构造下一层。

### 1.2 非目标

本设计不负责：

- 确定 DSL 的最终词法和语法；
- 实现 Word 的分页、断行、字体整形或渲染引擎；
- 执行 TOC、PAGE、REF、MERGEFIELD 等 Word 域；
- 执行邮件合并、文档比较、打印或 PDF 导出；
- 生成宏程序、OLE 程序或 ActiveX 程序；
- 将任意 DOCX 无损提升为高层语义 HIR；
- 以 Rust `unsafe` 绕过内存安全规则。

## 2. 术语

**DSL Source**：
用户编写的源文本。包含声明、表达式、模板控制流和文档构造语句。

**Lossless CST**：
由 lexer/parser 构造的无损语法树，保留 token、trivia、错误节点和源码范围，供诊断、formatter 与 LSP 使用。

**Surface AST**：
作者语法的 typed CST 视图。它不复制源码文本，也尚未完成语法糖展开、名称解析、类型检查或文档语义检查。

**Core AST**：
Surface AST 去除 prose、Markdown 便捷写法等语法糖后的前端内部模型。Core AST 仍使用 DSL 领域值，不含 Word 承载选择、OOXML QName、部件名或关系 ID。

**Document Intent / HIR**：
经过展开和语义检查的高层文档意图。它知道标题、段落、表格、目录、引用和样式角色，但不知道 OOXML QName、部件名或关系 ID。

**Word Plan / MIR**：
选择目标 profile 后的 Word 承载计划。它知道 story、section、Word 样式图、编号定义、范围锚点、域表示和 Word 量纲，但不知道 XML 标签和 OPC 部件路径。

**Package Plan / LIR**：
可以确定性序列化为 DOCX 的 OPC/OOXML 计划。它包含 PartGraph、RelationshipGraph、ContentTypeMap 和类型化 XML 节点。

**Story**：
一个独立的 Word 内容流。正文、页眉、页脚、脚注、尾注、批注正文和文本框内容属于不同 story。

**Range**：
同一个 story 中两个稳定 cursor 之间的区间。批注、书签、权限、自定义 XML 范围和部分修订通过 range 表达。

**Asset**：
高层输入资源，例如图片、字体文件或嵌入包。Asset 尚未决定最终部件名和关系。

**Resource**：
MIR 中已经选择 Word 承载方式并完成共享策略的资源。

**Capability Profile**：
目标 Word/OOXML 能力集合，例如 Strict Core、Word Transitional 或 Word 365 Extensions。

**Fallback**：
目标 profile 不支持原始意图时采用的显式有损表示。

**Preserved Opaque Content**：
从输入 DOCX 读取、当前实现不解释、但在 round-trip 中保持原始字节和相对位置的内容。

**Unchecked Content**：
由调用者主动插入、无法由当前 schema 模型证明合规的 XML、属性、部件或关系。

## 3. 跨层契约

### 3.1 每层知道什么

| 层 | 知道 | 不知道 |
|---|---|---|
| Lossless CST | token、trivia、错误节点、源码 span | 名称含义、Word 结构、OOXML、OPC |
| Surface AST | 作者语法的 typed 结构、模板控制流、源码 span | desugar 结果、Word 结构、OOXML、OPC |
| Core AST | 去糖后的前端节点、typed 字面量、待解析名称 | capability、Word 承载、QName、部件与 ZIP |
| HIR | 文档意图、逻辑样式、逻辑符号、数据绑定意图 | QName、部件名、`rId`、twips、EMU、ZIP |
| MIR | Word story、section、范围、样式图、编号、Word 量纲、能力决策 | XML 标签、命名空间前缀、部件路径、最终 `rId` |
| LIR | typed QName、schema value、部件图、关系 handle、内容类型 | DSL 语法、语义推断、fallback 选择 |
| Emitter | XML lexical value、ZIP entry、确定性编号 | 文档意图、Word 降级策略 |

### 3.2 单向依赖

依赖方向只能向下：

```text
DSL Source -> Lossless CST -> Surface AST -> Core AST -> HIR -> MIR -> LIR -> Emit
```

下层模块禁止导入上层节点类型。诊断所需的源码信息通过轻量 `OriginId` 或 `SourceSpan` 传递，而不是让 LIR 依赖 CST 或前端 AST。

### 3.3 决策只发生一次

- 语法糖展开：Surface AST → Core AST。
- 模板控制流、名称解析和类型检查：Core AST → HIR。
- capability 与 fallback：HIR → MIR。
- Word 结构正规化：HIR → MIR。
- 部件、关系和 QName 选择：MIR → LIR。
- `rIdN`、部件序号和 XML lexical value：LIR → bytes。

LIR 不允许再次选择 fallback。Emitter 不允许补造缺失关系、修正表格或猜测命名空间。

### 3.4 不变量逐层增强

| 阶段 | 新增保证 |
|---|---|
| Lossless CST | 输入无损保留，语法错误和源码位置可追踪 |
| Surface AST | 作者语法可由 typed 节点访问，不复制或猜测源码 |
| Core AST | 语法糖已展开，前端值形状与局部不变量成立 |
| HIR | 名称已解析，类型正确，逻辑引用存在，文档意图自洽 |
| MIR | 可由选定 profile 承载，story/range 合法，Word 结构已正规化 |
| LIR | 部件图闭合，关系无悬空，XML 内容模型和属性值可验证 |
| DOCX | ZIP、OPC、XML 编码完成，输出顺序确定 |

## 4. DSL、CST 与前端 AST

### 4.1 DSL 的两种动态行为必须分离

生成时控制流包括：

- 变量；
- 条件；
- 循环；
- 函数；
- include；
- 模板参数；
- 用户定义的可复用片段。

这些结构由 DSL 编译器执行，进入 HIR 前必须展开。

Word 文档自身的动态功能包括：

- PAGE；
- NUMPAGES；
- TOC；
- REF 与 PAGEREF；
- MERGEFIELD；
- DOCVARIABLE；
- SDT data binding；
- 打开文档后由 Word 更新的字段结果。

这些功能必须进入 HIR/MIR 并最终持久化到 OOXML。DSL 的 `for` 循环与 Word 邮件合并不是同一概念，不能共用一个 IR 节点。

### 4.2 AST 职责

AST 只保存：

```text
AstNode {
    kind: AstKind,
    span: SourceSpan,
}
```

AST 可以包含尚未解析的名称和模板表达式。AST 不负责：

- 样式继承检查；
- 书签和交叉引用解析；
- 表格占用网格检查；
- capability 判断；
- Word 单位换算；
- OOXML 顺序检查。

### 4.3 v0.24 Pure Frontend、nominal type 与 context-aware 实例化计划

参数语言、nominal enum、option、match、用户 callable、comprehension 和动态 table row/cell 都属于 `Surface AST -> Pure Frontend -> Core AST` seam，不属于任何文档 IR：

```mermaid
flowchart LR
    S[Surface CST/AST] --> B[Schema and lexical binding]
    I[Immutable InputValues] --> B
    B --> T[TypeCatalog and host normalization]
    T --> K[Callable signatures and DAG]
    K --> P[Typed expression and match plans]
    P --> E[Budgeted exact evaluator]
    E --> X[Finite block/inline/table expansion plan]
    X --> C[Typed Core construction]
```

当前实现按职责拆为八个前端模块：

- `frontend/input.rs`：exact decimal、递归 `InputValue`、保留重复 key 的 JSON object/array 解码，以及 validated enum/option 实值；
- `frontend/type_catalog.rs`：nominal enum catalog、递归参数/字段/callable 类型解析、host-value 与 default 归一化；
- `frontend/match_plan.rs`：enum/option pattern resolve、重复/不可达/穷尽检查、arm-local binding type 与确定性 arm selection；
- `frontend/expression.rs`：唯一的 expression lowering、`TypedExprPlan`、静态类型/运算规则、expression match、function call 与 comprehension 计划；
- `frontend/callable.rs`：function/component catalog、参数 shape、静态 context/type 检查、调用图与无环校验；
- `frontend/eval.rs`：无 I/O 的 typed-plan evaluator、plan cache、match、option sugar、record 成员访问、lexical local lookup、函数调用和共享 collection/iteration/call budget；
- `frontend/expand.rs`：`if`/`match`/`for`/component 遍历、`ExpansionId`、block/inline/table-item/row-item context-aware 实例化结果和 output/expansion budget；
- `frontend.rs`：参数 schema、递归 host value 校验、顺序 binding、catalog 建立/验证和进入 Core 的单一 façade。

展开计划以 `(ExpansionId, SourceSpan)` 为 key 保存插值文本、已求值 constructor bool、`if`/`match`/`for` 选出的 context-aware syntax instance，以及 component 生成的 block/inline sequence。`ExpansionContext = Blocks | Table | TableRow` 约束每个控制流 body 能产出的节点种类；table 只接收 header/row/control，row/header 只接收 cell/control，普通 story 仍只接收 block。表达式先 lowering 为以 `SourceSpan` 缓存的 `TypedExprPlan`；循环与 component 的重复实例只执行该 plan，不重新解析 token。`SourceSpan` 负责回溯作者源码，`ExpansionId` 区分同一 CST 或 component body 的多次实例化；两者都不成为 Core/HIR/MIR/LIR 的文档身份。

所有 block story 共用同一计划：section 正文、header/footer、note/endnote、comment body、textbox、block content control 与主文档不建立第二套 evaluator。table cell 的 block body 也回到这条 story-aware block lowering；table/row 两层只增加前端 grammar context，不增加文档 IR control-flow 节点。inline component 同样通过当前实例切换后进入既有 typed inline lowering，因此 bookmark、revision、note 与 style 语义不被压成字符串。当前硬边界为每个递归 host collection、generated collection item 与总循环/comprehension 步数 100,000、活动控制流展开深度 128、展开节点 50,000、scalar token expression 512 个节点、callable 1,024 个、单 callable 参数 64 个、调用图边 10,000 条、总调用 100,000 次和活动调用深度 128；越界在 Core 构造前产生稳定诊断。

表格统一使用 `@table(...) { @thead / @row / @cell }` 结构化 body 语法（已移除旧 `header:`/`rows:` 参数形式），由 Pure Frontend 先固化为有限 header/row/cell sequence，再由 Surface lowering 构造既有 Core `Table/TableRow/TableCell`；row/cell 内容控件使用 `sdt: { kind: .<kind>, ... }`。header placement、空展开、span literal、row/cell 内容控件约束在 Core 边界闭合。后续 HIR → MIR 继续独占 occupancy/width 求解，并在分配扁平 matrix 前 checked `row_count × column_count` 且限制 1,000,000 slot。

Surface 语法采用可选顶部 `--- ... ---` Code preamble 与 `@` 触发的 Markup body 两模式切分、统一的 `.variant` 点前缀枚举值与 `{ ... }` record；这些表面形式在 `Syntax -> Frontend -> Core` 边界完全归一化，不改变 Core/HIR/MIR/LIR 的类型模型、确定性输出或 OOXML schema 边界。

v0.25 的 table/row/cell 直接格式在同一 Surface → Core 边界闭合形状和值域：table format 保存 alignment/indent/direction/cell-spacing/default-margins/borders/shading，row format 保存 typed height 与三态 allow-split，cell format 保存 margins/borders/shading/vertical-alignment/text-direction/wrap/fit-text。它们与 table/row/cell 一同跨 Core/HIR/MIR 传播，不进入通用 property map；MIR 负责把绝对长度正规化为 twips，并让纵向 continuation cell 继承起始 cell 的格式。LIR 仅保留 schema-ready enum/twips/explicit-bool；emitter 只按 `CT_TblPr`、`CT_TrPr`、`CT_TcPr` 顺序序列化，不推导或修复上游格式。

v0.26 的 page/section 标准版式继续遵守同一 per-layer typed seam：Surface/Core 把 preset/custom page size、可选 orientation、uniform/four-side margins、header/footer distance、gutter、mirror-margins、equal-column count/spacing/separator 闭合为 `SectionFormat`；HIR 只保留 Word-independent length 与 semantic enum；MIR 才把长度正规化为 twips、展开纸型并在 landscape preset 上交换宽高；LIR 只保存 `PageProperties`/`SectionColumns` 的 schema-ready 值。`Optional<bool>` 保留省略、显式 true、显式 false 三态；emitter 只按 `CT_SectPr` 顺序写 `pgSz/pgMar/mirrorMargins/lnNumType/cols`，不求解页面布局。

v0.27 的排版基础（`@page_break`/`@column_break`/`@br`/`@tab`/`@link`）与多级编号/列表（`numbering`、`@list`/`@item`、`id:`/`continue_from:`、`apply_to_headings`）沿同一单向分层推进：Pure Frontend 为 `@list` 新增 `ExpansionContext::List` 以便在 Core 之前有限展开列表内 `@if`/`@for`/`@match`；Core 校验 URL scheme allowlist、1–9 级深度与 `%k` 占位符；HIR 解析前向书签链接目标与 story 局部列表续编 ID；MIR 将多级编号、块级 `@item { ... }` 续段缩进、列表续编共享 `NumberingInstanceId` 以及按需 `apply_to_headings` 标题编号绑定全部正规化；LIR 仅携带按 story 局部去重的外部超链接关系与 schema-ready `AbstractNumbering`/`NumberingInstance`/`HeadingNumberingBinding`，emitter 按 `CT_Lvl`、`CT_Num`、`CT_PPr`、`w:hyperlink` 与 `.rels` 的固定顺序输出。

`fn` 只返回 data，`component` 只返回 `blocks` 或 `inline`，三种调用 context 在 catalog 阶段区分。catalog 先建立声明签名供顺序 `let` 调用；binding 类型确定后再统一验证函数体、default、调用实参、context 与 DAG。`TypeCatalog` 是参数 schema、callable 和 expression lowering 共用的 nominal type seam；`TypedExprPlan` 是静态分析和运行求值之间的唯一表达式接口，实值与声明返回类型仍在执行边界复查。

list comprehension 的 local 只进入 element/filter 的 evaluator scope；match present binding 只进入对应 expression/block arm。iterable 或 scrutinee 在外层 scope 求值，未选 arm 不执行；comprehension/range/binding/callable/enum/option/match/循环与 plan cache 均在 typed Core 前消失，Core lowering 只消费已实例化内容，不能看到或重新执行表达式。

## 5. 高层 IR：DocumentIntent

### 5.1 定位

HIR 表达用户想得到的文档，而不是 Word 如何存储它。HIR 可以包含 Word 领域能力，但不包含 OOXML 实现细节。项目只有 Word 输出目标，因此不应为了虚构的多后端而削弱内容控件、域、修订和批注的语义。

### 5.2 顶层结构

```text
DocumentIntent {
    metadata: Metadata,
    defaults: DocumentDefaults,
    theme: ThemeIntent,
    styles: StyleCatalog,
    body: BlockSequence,
    headers_footers: HeaderFooterCatalog,
    assets: AssetCatalog,
    annotations: AnnotationSet,
    data_sources: DataSourceCatalog,
    policies: DocumentPolicies,
}
```

当前 v0.26 可执行 HIR 已把 section 正文与 header/footer region 都提升为 `FlowArena` 中的独立 `Flow`；`Section` 保存正文 `HirFlowId`、独立 typed `SectionFormat { page, columns, line_numbering }` 和六槽 `HeaderFooterBinding`，`RegionCatalog` 保存 `HeaderFooterKind × HeaderFooterSlot × Flow` 及 source origin。版式值不与 story ownership 混合；批注、脚注、文本框等 story 也不应重新引入直接嵌套的 block vector。

### 5.3 块级节点

```text
Block =
    Paragraph
  | Heading
  | List
  | Table
  | Figure
  | Quote
  | CodeBlock
  | MathBlock
  | Toc
  | Section
  | BlockContentControl
  | PageBreak
```

高层表格使用二维语义：

```text
Cell {
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    content: BlockSequence,
}
```

HIR 不出现 `w:gridSpan`、`w:vMerge` 或 Word 表格网格 continuation 节点。

当前 v0.10 merged-table slice 已落实该 seam：Surface/Core/HIR 的 string shorthand 与 typed cell record 统一降级为 `content + NonZero row_span/column_span`；HIR → MIR 的私有 `NormalizeTables` 模块按行放置 cell、跳过既有纵向占用并构造完整 `CellOccupancy` matrix。越界、交叉占用和未覆盖逻辑列产生 emission 前诊断。MIR 同时生成物理 Word row/cell plan：水平 continuation 不生成独立 cell，纵向 continuation 生成带终止空段落的 cell；LIR 只接收已验证的 `grid_span`、合计 twips width 和 `None|Restart|Continue`。

当前 v0.11 complex-width slice 在同一表格 seam 上加入独立的 width plan：Core/HIR 保存可选 `Fixed|Autofit` layout、可选 table preferred width 和 `Auto|Absolute|Percent` columns；MIR 才转换为 `Auto|Twips|PercentFiftieths`。全绝对列宽的默认 table width 仍为 twips 总和且默认 fixed；其他列宽组合默认 auto/autofit。mixed-width merged cell 不做跨量纲猜算，LIR 以缺省 `tcW` 表示没有精确 preferred width。

当前 v0.17 floating-textbox slice 复用同一个 block/flow seam，而不是把 `w:txbxContent` 塞进 drawing node：

```text
Surface textbox { blocks }
  -> Core Textbox { semantic anchor/wrap/insets/locks, Vec<Block> }
  -> HIR Textbox { content: HirFlowId }
  -> MIR Textbox { content: StoryId<TextBox>, EMU geometry }
  -> LIR WordTextbox { wp anchor + wps shape plan + DocumentBlocks }
  -> ordered w:drawing/wp:anchor/a:graphic/wps:wsp
```

HIR `FlowArena` 消除递归尺寸问题；MIR 将 body 变成独立 `StoryKind::TextBox`，并在该层固定默认 body insets、换算 EMU。LIR 与 emitter 只接收已解析的 relativeFrom、signed posOffset、extent、wrap、z-order、visibility 和 locks。textbox 内 image 的 relationship 仍归所属 package story/part；textbox 与 inline image 在同一 part 内共用 source-order drawing-ID 分配器。



当前 v0.17 paragraph-formatting slice 在同一个 paragraph seam 上贯通：

```text
Surface paragraph arguments / paragraph-style properties
  -> Core ParagraphFormat<Length, CharacterIndent, Decimal, CascadeBool>
  -> HIR Paragraph.direct / ParagraphStyleProperties.format
  -> MIR WordParagraphFormat<Twips, HundredthCharacters, Multiple240>
  -> LIR WordParagraphFormat
  -> schema-ordered w:pPr children
```

- 结构 style/numbering 与 direct format 分离；`ParagraphFormat` 聚合 alignment、双向阅读 direction、六态 horizontal/vertical text direction、outline level、physical/character indentation、spacing、pagination、East-Asian typography toggles、borders、shading 与 tabs。paragraph 与 paragraph style 调用同一个 lowering，不建立第二套 property schema。
- Core/HIR 保留 `start`/`end` 逻辑方向、绝对长度、百分之一字符、line-spacing rule 与省略/真/假的级联区别。MIR 才合法化为 twips、signed character-unit integer、`auto|exact|atLeast` 和 Word 枚举。
- 同轴 physical/character indentation 互斥，所有 first-line 形式与 hanging 形式互斥；显式 `false` 一直保留到 LIR 并写为 `w:val="0"`。
- LIR emitter 遵守 `CT_PPrBase` 次序：style → keeps/page/widow → numbering/line-number suppression → borders/shading/tabs → hyphenation/CJK typography/bidi → spacing/indentation/contextual spacing → justification/text-direction/text-alignment/outline；`sectPr` 仍在 `CT_PPr` 最后。
- section-level line numbering 独立保存为 `WordLineNumberingPlan`，在 `sectPr` 中按 schema 顺序写 `w:lnNumType`；paragraph 的 `include|suppress` 只控制 `w:suppressLineNumbers`，两者不能混为一个字段。
- prose、heading、list item 与 table-cell paragraph 仍只暴露其各自语法允许的直接参数；未开放参数不能静默传播到错误节点。


### 5.4 行内节点

```text
Inline =
    Text
  | StyledSpan
  | Link
  | Field
  | BookmarkRange
  | CommentRange
  | RevisionRange
  | Footnote
  | Endnote
  | InlineImage
  | InlineMath
  | Ruby
  | InlineContentControl
  | LineBreak
  | SoftBreak
  | Tab
```

当前可执行 inline-formatting slice 在 Surface/Core/HIR 中还保留 `Strong`、`Emphasis`、`Underline`、`Superscript`、`Subscript`、`Strikethrough` 六种 typed wrapper；每个 wrapper 只持有嵌套 `InlineSequence` 和覆盖完整定界符的 source span。MIR lowering 将它们合并为 run properties：`bold`、`italic`、single underline、baseline position 和 single strikethrough；相邻文本只在 effective properties 完全相同时合并。它们是通往完整 `StyledSpan`/`CharacterProperties` 模型的窄实现，不把 Surface 定界符带入 HIR 之后的层。

当前 v0.14 将 Surface 的 `[[bookmark(name:) [content]]` 降为 HIR `Bookmark { symbol: HirBookmarkId, content, origin }`，而不是伪装成 text/run。`word.ref` 与 `word.page_ref` 仍进入统一 `FieldIntent`，只把目标保存为同一 `HirBookmarkId`。正文与 header/footer 共用一个逻辑 symbol catalog；footnote/endnote 可以引用这些符号，但不能声明 bookmark。

当前 v0.15 将 Surface 的 `[[comment(author:, initials:) [anchor] { body }]]` 降为 HIR inline `CommentRange { comment: HirCommentId, content, origin }`，对应 catalog entry 为 `Comment { author, content: HirFlowId, origin }`。anchor 与 body 保持不同语义：anchor 是 main story 中的非空同段 inline range，body 是 `FlowArena` 中独立、非空的 comment flow。当前 profile 不允许 header/footer/note story comment，也不允许 nested comment；这些限制在 Core/HIR 阶段诊断。

当前 v0.16 将 Surface 的 `[[revision(kind:, author:, date:) [content]]` 降为 HIR inline `RevisionRange { revision: HirRevisionId, content, origin }`，catalog entry 保存 typed `Insert|Delete`、author、可选 RFC 3339 date 与 provenance。当前只允许 main story 中的非空同段 range；内容仅接受 text 与现有六种 inline-formatting wrapper，拒绝 field/bookmark/comment/note/nested revision 和其他 story。

当前 executable character-format slice 将 `style <name>: character` 注册到独立 typed catalog，并把 `span(style?: ..., font?: ..., color?: ...) [content]` 降为 HIR `Inline::Span { style: Option<CharacterStyleId>, direct: CharacterStyleProperties, content }`。MIR 将可选 style reference 和逐字段合并后的 direct properties 折叠到每个 inner run；span 两端设置 merge barrier，嵌套时最内层显式 style/direct 字段胜出。LIR 在 `w:rPr` 首位写可选 `w:rStyle`，随后按 schema order 写 direct properties，因此直接格式遵循 Word 级联并覆盖命名字符样式。paragraph/character style 名称可同名但按使用上下文解析，错误 kind 在 Core 阶段诊断。

### 5.5 安全域模型

已知域使用类型化意图：

```text
FieldIntent =
    PageNumber
  | PageCount
  | Date(DateFormat)
  | CrossReference(SymbolRef)
  | PageReference(SymbolRef)
  | TableOfContents(TocOptions)
  | MailMerge(MergeField)
  | DocumentVariable(VariableName)
```

任意 Word field instruction 不进入安全 HIR。它属于 expert/unchecked 能力，因为错误 instruction 可能在 Word 中产生不可预期的更新结果。

### 5.6 样式

```text
StyleDefinition {
    name: StyleName,
    kind: StyleKind,
    based_on: Optional<StyleName>,
    next: Optional<StyleName>,
    properties: StyleProperties,
}

StyleProperties {
    paragraph: ParagraphProperties,
    character: CharacterProperties,
    table: TableProperties,
}
```

禁止使用通用 `HashMap<String, String>` 表达已知样式属性。长度、颜色、布尔值、枚举和主题槽必须是不同类型。

主题引用必须保留为主题引用，不能在 HIR 中提前解析为固定 RGB 或字体名。否则用户在 Word 中切换主题时，文档不会按预期变化。

### 5.7 逻辑符号

HIR 使用逻辑符号，不直接使用 Word bookmark name：

```text
SymbolId(u32)

SymbolKind =
    Heading
  | Figure
  | Table
  | Equation
  | Bookmark
```

DSL 逻辑名在 Core → HIR 时解析为 typed ID。v0.14 的 `SymbolCatalog` 先收集 main/header/footer 中的声明，再统一解析 pending REF/PAGEREF，因此前向和跨这些 story 的引用不依赖遍历顺序。合法化为 Word lexical bookmark name、处理长度限制和冲突属于 MIR/LIR 职责；源码逻辑名不得下沉到 field instruction。

### 5.8 Range 与重叠标记

批注、书签、权限、自定义 XML 范围和修订可能交叉，不能全部表示为嵌套树。

```text
Range {
    start: Cursor,
    end: Cursor,
    kind: RangeKind,
}

Cursor {
    inline: InlineId,
    offset: TextOffset,
}
```

`TextOffset` 必须落在 UTF-8 字符边界。IR 冻结后 cursor 才稳定。lowering 收集同一段落中的全部范围边界，将文本切分为 Word run。range 不得跨 story；跨 story 必须产生语义错误。

当前 v0.14 的可执行子集只允许同一 inline sequence 内的 bookmark range。MIR `Paragraph` 保存独立于 `Run` 的有序 `RangeEvent { run_boundary, kind: BookmarkStart|BookmarkEnd, origin }`；boundary 是 run 间隙而不是某个 `Run` 的可选字段。range 两端是 run-merge barrier，避免相同字符属性的相邻文本合并后越过书签边界。LIR 把事件降为同段 `BookmarkMarker` atom tape，并为声明按顺序分配 `w:id = 0..` 与 `DslBookmark1..`；REF/PAGEREF 从同一 typed bookmark plan 取得 lexical name。这样 marker、field target 与 ID 始终来自一个 catalog。

v0.15 的 legacy comment 使用同一 seam：`CommentStart`/`CommentEnd` 与 bookmark events 共同保存于段落的有序 `RangeEvent` 列表，且两端同样阻止 run merge。comment ID 由 typed catalog 映射，不与 bookmark ID 复用；LIR 在 end marker 后立即插入同 ID 的 comment-reference atom。当前只开放 main story 的同段非空 anchor，不伪造跨段 cursor 能力。

### 5.9 HIR 不允许出现的内容

- `w:p`、`w:r`、`w:sectPr` 等 QName；
- `rId5`；
- `/word/document.xml`；
- `mc:Ignorable`；
- twips、half-points、EMU 的裸整数；
- VML 字符串片段；
- ZIP entry；
- 未类型化的 OOXML 属性袋。

## 6. 中层 IR：WordPlan

### 6.1 定位

MIR 的正式名称为 Word Plan，而不是 Layout IR。项目只描述页面设置、锚定和布局约束，不计算最终分页、断行或字形位置。

```text
WordPlan {
    settings: WordSettingsPlan,
    definitions: DefinitionPlan,
    stories: StoryArena,
    sections: SectionPlanList,
    ranges: RangePlan,
    fields: FieldPlan,
    resources: ResourcePlan,
    comments: CommentPlan,
    revisions: RevisionPlan,
    capabilities: CapabilityManifest,
    preserved: PreservedContent,
}
```

### 6.2 Story

```text
StoryKind =
    Main
  | Header(HeaderKind)
  | Footer(FooterKind)
  | Footnotes
  | Endnotes
  | CommentBodies
  | TextBox
```

每个 story 是独立内容流和独立 range 空间。不同 ID 族必须使用不同类型：

```text
CommentId(u32)
BookmarkId(u32)
DrawingId(u32)
NumberingId(u32)
FootnoteId(i32)
RelationshipHandle(u32)
```

不能用一个通用整数表示所有 OOXML ID。

当前 v0.12 以 `StoryArena` 分配稳定 typed `StoryId`。`Section` 保存正文 story 与六槽 `HeaderFooterReferences`；header/footer story 由唯一 section 槽位拥有，正文 story 可由多个 section slice 引用。MIR story 仍只保存内容与 origin，不包含 OPC part name、content type 或 relationship ID。

当前 v0.15 进一步把每个 legacy comment body flow 分配为 `StoryKind::Comments` story，并由 typed comment plan 唯一拥有；main story 只保留 anchor range events。comment story 的 field 更新需求与图片资源会参与全局聚合及 part-local relationship 规划，但不会被拼入 main story。

### 6.3 样式 lowering

HIR → MIR 时：

1. 检查样式继承环；
2. 区分段落、字符、表格和编号样式；
3. 分配稳定的 Word style ID；
4. 识别内置样式；
5. 保留 `basedOn`、`next`、link 和主题引用；
6. 计算 effective style 供冲突检查和 fallback 使用；
7. 不把所有属性扁平化成直接格式。

完全扁平化会丢失主题切换、样式继承和用户在 Word UI 中修改样式的能力。

### 6.4 列表 lowering

- 将高层嵌套列表编译为 abstract numbering definition；
- 为每个列表实例建立 numbering instance；
- 处理 level、start override、重新起始和 legal numbering；
- 段落只引用 typed numbering handle；
- 不在 HIR 中暴露 `numId` 和 `ilvl`。

### 6.5 表格 lowering

- 将 row span 和 column span 展开为矩形占用网格；
- 拒绝相互交叉、越界或产生非矩形占用的合并；
- 生成 horizontal span 和 vertical merge restart/continue 计划；
- 确保每个 Word 单元格末尾至少有一个段落；
- 计算逻辑列宽和 Word table grid；
- 在此阶段处理行属性、重复表头和分页约束。

当前 v0.11 可执行子集已完成 span/grid 和复杂 preferred-width 主路径：支持 fixed/autofit、table-level auto/absolute/percent width、auto/absolute/percent columns 及其合并计划。网格与宽度正规化集中在私有深模块，Surface 与 emitter 都不复制占用或量纲组合算法。仍保持 string cell content、可选单行 header 的窄面；嵌套 block、row properties 和 cell formatting 未开放。


### 6.6 Section lowering

HIR 中 section 包围内容。MIR 保留逻辑 section boundary，不要求调用者知道 `sectPr` 的特殊 XML 放置方式。

MIR → LIR 才负责：

- 非最后一节的 `sectPr` 放入相应段落属性；
- 最后一节的 `sectPr` 放入 body 末尾；
- 生成 header/footer reference；
- 处理 first/even/default header/footer；
- 处理页码重新起始和页面方向。

当前 v0.12 已贯通 header/footer 主路径：

1. Surface/Core 验证 `kind: default|first|even`、非空 region 与同 section 同类同 kind 唯一性；
2. Core → HIR 把正文和每个 region 分配为独立 flow，并记录 `Owned` binding；
3. HIR → MIR 把每个 flow 恰好消费一次，建立 `StoryArena`；每个槽位保留 `Inherit | Owned(StoryId)`，不把 region 内容复制到 section；
4. MIR → LIR 为每个实际 region story 建立 typed header/footer handle 和 part；section 只生成本地 `Owned` 槽位的 handle reference，省略槽位由 Word 按上一节同槽继承，同时 lowering 跟踪有效 first/even 槽位以生成 `titlePg` 和 document-level `evenAndOddHeaders`；
5. `PackagePlan` 统一拥有 part graph 与 relationship graph：main document 指向 header/footer parts，region story 内图片只从所属 region part 指向 media part；
6. emitter 只消费已解析 handle，按 XSD 次序在 `sectPr` 开头写 header/footer references，在 header/footer part 中复用 paragraph/table/image writer，不重新分配 relationship。

继承以 header/footer × default/first/even 六个槽位分别进行；本地声明只覆盖同槽，其他槽继续继承，当前语法尚无显式清除槽位。header/footer part number 和 relationship ID 按 section 顺序、header 后 footer、default/first/even 槽位顺序确定性分配。

v0.26 在该 story/placement 主路径上补齐标准页面版式：

1. Surface/Core 验证纸型 preset 或 custom width/height、方向一致性、四边边距与 page-distance 范围、`1..=45` 等宽栏数、可选栏间距/分隔线，以及所有 nested record 的缺失/未知/重复字段；
2. Core → HIR 逐字段重建独立 `SectionFormat`，保持 `pt|mm|cm|in` rational length 和 `Optional<bool>`，不引入 QName 或 Word 单位；
3. HIR → MIR 是唯一 Word page normalization seam：预设纸型映射到 canonical twips，landscape preset 交换宽高，自定义尺寸保持作者宽高，所有 margin/distance/column spacing 转为 twips；
4. MIR → LIR 只传播 `WordPagePlan`/`WordColumnPlan` 到 schema-ready `PageProperties`/`SectionColumns`，consumer-default 隐式 section 仍无 properties；
5. emitter 在既有 header/footer references 与 section break 之后，严格按 `pgSz → pgMar → mirrorMargins → lnNumType → cols → titlePg` 写入；显式 false 使用 `w:val="0"` 或 `w:sep="0"`，省略值不生成节点；
6. 当前栏模型只支持 equal-width `w:cols`，不开放逐栏 `w:col`；分页计算仍由 Word 完成。有效路径由 legacy XML regression、deterministic library/CLI bytes 和 OOXML SDK schema validation 约束，非法路径在 package emission 前 no-write。

### 6.7 Note lowering

当前 v0.13 已贯通 footnote/endnote 的完整 typed 路径：

1. Surface/Core 把 `note(kind: footnote|endnote) { ... }` 解析为“行内引用 + 非空 block body”，拒绝缺失/重复/未知参数、非法 kind、header/footer 中的引用与递归嵌套；
2. Core 的 `NoteCatalog` 按引用首次出现顺序分配不可伪造 handle；Core → HIR 为每个 note body 注册独立 `Flow`，正文 inline 只保留 typed reference；
3. HIR → MIR 把每个 note flow 恰好消费为一个 `StoryKind::Footnotes|Endnotes` story，并用 `NotePlan` 保留 kind、story handle 与 source origin；main story 的 run 只引用 `MirNoteId`；
4. MIR → LIR 按 kind 分组并分别从 1 开始分配 `WordNoteId`，把同一个 typed mapping 同时用于正文 reference run 和 note entry；每种存在的 note part 自动前置 `separator(-1)` 与 `continuationSeparator(0)`；
5. `PackagePlan` 为存在的种类加入 `/word/footnotes.xml`、`/word/endnotes.xml`、main-document relationship 与 content-type override；note story 中的图片只从对应 note part 建立局部 image relationship；
6. emitter 注入正文 `w:footnoteReference|w:endnoteReference` 和注释首段 marker，序列化 special entry 与普通 body blocks；注释 body 中的 dirty field 参与 document-level `updateFields` 聚合。

ID 作用域按 footnote/endnote 两类独立；调用者和 emitter 都不能按文本或位置临时猜测 `w:id`。当前不开放自定义标记、编号/重启/位置策略、节级 `footnotePr/endnotePr` 与 continuation notice。

### 6.8 Field lowering

```text
WordFieldPlan {
    instruction: FieldInstruction,
    cached_result: Optional<InlineSequence>,
    dirty: bool,
    locked: bool,
    representation: FieldRepresentation,
}
```

`FieldRepresentation` 决定使用 simple field 还是 begin/separate/end 复杂域。生成器不执行域，只持久化 instruction、cached result 和更新标记。
当前 v0.4 field 垂直切片按上述 seam 落地：

| 层 | PAGE/NUMPAGES | TOC |
|---|---|---|
| Surface/HIR | `{{ word.page_number() }}` / `{{ word.page_count() }}` → typed inline intent；不允许 raw instruction | `word.toc(levels: M..=N, include_page_numbers: bool, hyperlinks: bool)` → typed block intent；范围验证为 `1 <= M <= N <= 9` |
| MIR | `WordFieldPlan`；`Simple`、dirty、unlocked、无 cached result | typed TOC options → `WordFieldPlan`；`Complex`、dirty、unlocked、无 cached result |
| LIR | `w:fldSimple` 的 `PAGE` / `NUMPAGES` 指令 | `w:fldChar begin/separate/end` + `w:instrText`；typed builder 确定性生成 switches |
| Package | dirty field 触发 `word/settings.xml`、content type 和 main-document relationship | 同左；`w:updateFields w:val="true"` 请求 consumer 打开时更新 |

这条路径只生成持久化计划，不包含分页器或域 evaluator；因此 emitter 不生成伪页码/目录项，Word/WPS 等 consumer 才决定实际分页与域结果。不含 dirty field 的文档不新增 settings part，保持既有 package 字节路径不变。



### 6.9 Range lowering

MIR 将嵌套 inline tree 正规化为段落内的有序 atom tape，并保存独立 range/event：

```text
ParagraphPlan {
    atoms: InlineAtomList,
    events: RangeEventList,
    properties: ParagraphPropertyPlan,
}
```

所有 range 边界合并后统一切分 run，避免批注、书签、超链接和格式 span 各自重复切分文本。

当前 v0.16 的 executable plan 把 revision、comment 与 bookmark range event 合并到同一个 run-boundary 排序域。每个 legacy comment 的 `Start`、`End` 与紧随 end 的 reference atom 仍从一个 typed `WordCommentId` 取得数值；每个 insertion/deletion revision 由同一个 typed `WordRevisionId` 和 metadata catalog 生成配对 `RevisionStart`/`RevisionEnd`。所有边界都是 run-merge barrier，正文 marker、独立部件和 emitter 不允许各自重新分配 ID。

### 6.10 资源 lowering

- 图片按内容、媒体类型和共享语义规划去重；
- OLE、ActiveX 和嵌入包默认保持独立部件；
- 计算图片目标尺寸；
- 选择 inline 或 anchor；
- 保存替代文本；
- 保存外部链接意图，但不读取外部目标；
- 使用 `ResourceHandle`，不分配最终媒体路径或 `rId`。

### 6.11 Typed unit

HIR 可以保存毫米、英寸、磅、百分比和自动值。MIR 使用 Word 领域量纲：

```text
Twips(i32)
HalfPoints(u16)
Emu(i64)
PercentFiftieths(i32)
AngleSixtiethDegrees(i32)
```

单位转换集中在一个模块中。每次不可逆舍入都可产生诊断。禁止在 lowering 代码中散布裸乘法常量。

### 6.12 MIR 不允许出现的内容

- XML namespace prefix；
- XML 子元素排序；
- `[Content_Types].xml`；
- `.rels`；
- 最终部件路径；
- 最终 `rIdN`；
- ZIP 压缩参数；
- 尚未决定的 fallback。

## 7. 底层 IR：PackagePlan

### 7.1 顶层结构

```text
PackagePlan {
    parts: PartArena,
    relationships: RelationshipGraph,
    content_types: ContentTypeMap,
    conformance: ConformanceState,
}

Part {
    name: PartName,
    content_type: ContentType,
    body: PartBody,
}

PartBody =
    TypedXml
  | Binary
  | PreservedOpaque
  | Unchecked
```

### 7.2 PartGraph 与 RelationshipGraph

关系图独立于 XML 树：

```text
Relationship {
    source: PartHandle,
    target: RelationshipTarget,
    kind: RelationshipType,
}
```

XML 节点引用 `RelationshipHandle`，而不是字符串 `rId5`。Emitter 最后统一分配 `rIdN`，从而保证：

- relationship ID 唯一；
- 不存在悬空目标；
- 插入新资源不会发生 ID 冲突；
- 同一输入和配置得到稳定输出。

### 7.3 Typed XML

安全 LIR 不能退化为通用字符串 DOM：

```text
Element {
    name: String,
    attributes: Map<String, String>,
    children: ElementList,
}
```

该结构会把 XSD 内容模型、属性类型和元素顺序全部泄漏给调用者。

建议从官方 XSD 生成 schema metadata：

```text
SchemaElementId(u16)
SchemaAttributeId(u16)
SchemaTypeId(u16)
SchemaEnumId(u16)
QNameId(u32)
```

安全节点表示：

```text
XmlNode {
    element: SchemaElementId,
    attributes: AttributeList,
    children: ChildList,
}
```

安全 builder 检查：

- 父子内容模型；
- 子元素顺序；
- `minOccurs` 与 `maxOccurs`；
- 属性允许性；
- simple type；
- Strict/Transitional namespace family；
- MC 扩展规则。

这种方式可以覆盖完整标准词表，无需手写所有元素的 Rust struct。

### 7.4 Schema value

```text
SchemaValue =
    Bool(bool)
  | Signed(i64)
  | Unsigned(u64)
  | Decimal(DecimalValue)
  | Hex(BinaryValue)
  | Enum(SchemaEnumId)
  | QName(QNameId)
  | Relationship(RelationshipHandle)
  | Part(PartHandle)
  | Text(InternedString)
```

只有 unchecked 路径允许未验证 lexical string。

### 7.5 Emitter

Emitter 只执行：

1. 分配确定性的部件名；
2. 分配确定性的 relationship ID；
3. 将 schema value 编码为 XML lexical value；
4. 写 XML 部件；
5. 写关系部件；
6. 写 `[Content_Types].xml`；
7. 按 OPC 规则写 ZIP；
8. 返回输出 manifest 和诊断。

Emitter 禁止：

- 自动创建缺失关系；
- 猜测命名空间；
- 修改表格结构；
- 自动插入 fallback；
- 将 Strict 内容改写成 Transitional；
- 捕获错误后继续输出貌似成功的包。

## 8. Safe、Expert 与 Unchecked

### 8.1 三种访问级别

| 级别 | 接口 | 保证 |
|---|---|---|
| Safe Semantic | DSL 与 HIR builder | 语义可验证，profile 决策完整 |
| Expert Typed | typed OOXML/LIR builder | 可表达已知完整 schema，仍检查内容模型和 OPC |
| Unchecked | raw XML、raw attribute、raw part | 可超出已知 schema，输出显式标记为 unchecked |

低层不等于 unchecked。已知标准 OOXML 应尽量通过 Expert Typed 层表达，只有未知扩展或未建模新版本词表才进入 Unchecked。

### 8.2 不使用 Rust `unsafe fn`

Rust `unsafe` 表示调用者承担内存安全契约。生成一个 Word 无法打开的文件不会造成 Rust 未定义行为，因此不应设计：

```text
unsafe fn insert_raw_xml(fragment)
```

Rust 接口应使用醒目的命名空间：

```text
unchecked::xml_fragment
unchecked::attribute
unchecked::part
unchecked::relationship
```

文本 DSL 可以使用概念性语法：

```text
unsafe ooxml parent "w:pPr" {
    raw "<vendor:feature vendor:mode='x'/>"
}
```

该示例只说明风险边界，不是最终语法定稿。

### 8.3 Unchecked XML

```text
UncheckedXmlFragment {
    expected_parent: QName,
    insertion: InsertionPoint,
    namespaces: NamespaceBindings,
    content: XmlFragment,
    relationships: DeclaredRelationshipList,
    reason: String,
    origin: OriginId,
}
```

raw XML 中不允许硬编码易冲突的 `rIdN`。需要关系时必须引用 typed `RelationshipHandle`，由模板 hole 或结构化占位符在 emit 时填入。

### 8.4 Unchecked 仍不可绕过的规则

Unchecked 可以绕过 schema 和 Word 语义证明，但不能绕过：

- XML well-formedness；
- 合法 Part URI；
- Part name 唯一；
- ZIP 路径穿越防护；
- relationship 无悬空；
- content type 明确；
- 保留命名空间正确绑定；
- 调用者显式接受 unchecked 输出。

### 8.5 合规状态传播

```text
ConformanceState =
    Validated(TargetProfile)
  | Unchecked(UncheckedSiteList)
```

```text
EmitPolicy =
    ValidatedOnly
  | AllowUnchecked
```

默认 `ValidatedOnly`。选择 `AllowUnchecked` 后仍要在生成报告中列出所有 unchecked site、源码位置、父上下文和 reason。

### 8.6 PreservedOpaque 与 UncheckedGenerated

必须使用不同类型：

```text
OpaquePayload =
    PreservedOpaque
  | UncheckedGenerated
```

- `PreservedOpaque` 只能由 round-trip parser 创建，保存原始字节、hash 和相对位置。
- `UncheckedGenerated` 由用户主动插入，污染合规状态。
- 未修改的 preserved opaque 不应被错误归类为用户主动生成的 raw XML。

### 8.7 禁止后处理字符串补丁

不提供“序列化后对 XML 字符串做 replace”的正式接口。该操作无法维护：

- 命名空间；
- relationship；
- content type；
- XML 内容模型；
- 数字签名状态；
- round-trip opaque anchor。

所有扩展必须在 LIR 阶段进入。

## 9. Capability 与 Fallback

### 9.1 Profile

```text
TargetProfile =
    StrictCore
  | WordTransitional
  | Word365Ext
```

- `StrictCore`：Strict 词表中项目承诺的核心子集。
- `WordTransitional`：Word 默认 Transitional 输出，作为首个主要目标。
- `Word365Ext`：现代批注、WordprocessingShape、ChartEx 和 Microsoft 扩展能力。

### 9.2 支持状态

支持状态取决于“功能 × profile”，不是节点的固定属性：

```text
Support =
    Native
  | Fallback(FallbackPlan)
  | Passthrough
  | Unsupported
```

HIR → MIR 时计算并记录最终决策。

### 9.3 Fallback policy

```text
FallbackPolicy =
    Deny
  | Warn
  | Allow
```

| 策略 | 有损降级 | Artifact | 诊断 |
|---|---|---|---|
| Deny | 禁止 | 不产生 | Error |
| Warn | 允许 | 产生 | Warning |
| Allow | 允许 | 产生 | Manifest 中记录 decision |

`Allow` 也不能静默。

### 9.4 Capability manifest

每项决策至少记录：

- 请求的能力；
- 目标 profile；
- 选择的承载；
- 支持状态；
- 是否有损；
- 源码位置；
- 是否需要 Word 打开后更新；
- 是否产生 unchecked 内容。

## 10. Create 与 Round-trip

### 10.1 Create-new

```text
DSL Source -> Lossless CST -> Surface AST -> Core AST -> HIR -> MIR -> LIR -> DOCX
```

create-new 默认只生成目标 profile 所需的最小部件和属性，不生成 rsid、last rendered page break、printer settings 或未知命名空间内容。

### 10.2 Round-trip-preserve

```text
DOCX
  -> OPC/LIR Parser
  -> Known Word Projection + Preserved Opaque Anchors
  -> Selective Edit
  -> LIR
  -> DOCX
```

已有 OOXML 中可能只有格式结果，没有可恢复的作者意图。一个加粗段落无法可靠判断是标题、强调还是直接格式。因此不能承诺：

```text
DOCX -> 完整 DocumentIntent
```

Round-trip 只承诺：

- 将已知结构投影为可编辑 Word plan；
- 保存未知节点、属性和部件的原始内容；
- 保存 opaque 内容相对已知节点的位置；
- 只替换用户明确修改的子树；
- 不对未知内容重排、格式化或命名空间归一化；
- 检测已有数字签名并警告修改会使签名失效。

### 10.3 Imported origin

MIR/LIR 节点需要保存来源：

```text
Origin =
    Generated(OriginId)
  | Imported(ImportedNodeId)
  | PreservedOpaque(OpaqueId)
```

该信息用于诊断、选择性替换和 round-trip 保真，不应影响文档语义比较。

## 11. 诊断与结果模型

### 11.1 Diagnostic

```text
Diagnostic {
    code: DiagnosticCode,
    severity: Severity,
    stage: Stage,
    span: Optional<SourceSpan>,
    node_path: Optional<NodePath>,
    message: String,
    notes: DiagnosticNoteList,
}
```

阶段包括：

```text
syntax
semantic
capability
word-normalization
schema
opc
io
```

源码 provenance 从 AST 传递到 LIR。LIR 的内容模型错误应尽可能指回 DSL 中的原始表格、段落或样式声明，而不是只报告 `/word/document.xml` 中的行号。

### 11.2 Outcome

```text
Outcome<T> {
    value: Optional<T>,
    diagnostics: DiagnosticList,
    capability_manifest: CapabilityManifest,
}
```

规则：

- 存在 error 时不得返回可伪装为成功的 artifact；
- warning 不阻止 artifact，但必须保留；
- unchecked site 必须进入 manifest；
- I/O 失败与语义失败使用不同 diagnostic stage；
- panic 不用于处理用户输入错误。

## 12. Rust 模块布局

初期采用单个 library crate，以模块隔离层次；不提前拆分大量 crate。

```text
src/
├── lib.rs
├── diagnostic.rs
├── profile.rs
├── dsl/
│   ├── lexer.rs
│   ├── parser.rs
│   └── ast.rs
├── hir/
│   ├── document.rs
│   ├── content.rs
│   ├── style.rs
│   ├── symbol.rs
│   └── validate.rs
├── mir/
│   ├── document.rs
│   ├── story.rs
│   ├── range.rs
│   ├── style.rs
│   ├── table.rs
│   ├── field.rs
│   └── resource.rs
├── lower/
│   ├── ast_to_hir.rs
│   ├── hir_to_mir.rs
│   └── mir_to_lir.rs
├── lir/
│   ├── package.rs
│   ├── part.rs
│   ├── relationship.rs
│   ├── xml.rs
│   ├── schema.rs
│   └── value.rs
├── emit/
│   ├── xml.rs
│   ├── opc.rs
│   └── zip.rs
├── import/
│   ├── opc.rs
│   ├── xml.rs
│   └── preserve.rs
└── unchecked/
    ├── xml.rs
    └── part.rs
```

### 12.1 可见性

- `hir`：稳定公开，可供 Rust builder 使用。
- `mir`：默认 `pub(crate)`，可以提供只读调试视图，但不允许外部任意修改。
- `lir`：默认内部，通过 `expert-ooxml` feature 暴露受验证的 typed builder。
- `unchecked`：单独 feature，默认关闭。
- `emit`：仅暴露很小的外部接口。

### 12.2 不提前设计 pass trait

每个 lowering pass 当前只有一个实现。不要为 Surface AST → Core AST、Core AST → HIR、HIR → MIR、MIR → LIR 建立公共 trait。一个 adapter 时 seam 只是虚构间接层。

真正需要 seam 的位置包括：

- asset resolver 存在文件、内存和测试 adapter；
- 输出 sink 存在文件、内存和流式 adapter；
- 字体度量若未来引入多个真实实现；
- 外部资源策略存在禁止网络和受控网络两种 adapter。

## 13. 顶层接口

普通调用者只需要学习一个深模块接口：

```text
Generator {
    options: GenerateOptions,
}

Generator::generate(
    input: DocumentInput,
    output: WriteAndSeek,
) -> GenerationOutcome
```

高级调用者可以跳过 DSL parser，直接提交 HIR：

```text
Generator::generate_intent(
    intent: DocumentIntent,
    output: WriteAndSeek,
) -> GenerationOutcome
```

Expert Typed 和 Unchecked 入口放在独立命名空间，不混入普通 builder 的自动补全列表。

内部可以拆成多个 pass，但普通调用者不需要知道 pass 顺序、Word 部件布局和 XML Schema。

## 14. 内存与数据结构原则

1. HIR、MIR、LIR 使用不同 arena，不共享可变节点。
2. lowering 消费不可变输入并构造新输出。
3. 不使用贯穿整个编译器的 `Rc<RefCell<Node>>` 图。
4. 跨节点引用使用 typed arena ID。
5. QName、样式名、书签名和重复属性值可使用 interner。
6. 图片、OLE 和嵌入包使用共享不可变字节缓冲，避免在 pass 间复制。
7. Emitter 尽量流式写入 ZIP，不在内存中再次复制完整 DOCX。
8. 稳定排序只用于规范要求或确定性输出，不把无序集合伪装成 XML 子节点顺序。
9. `HashMap` 可以用于查找表，但 XML 子节点必须保存有序序列。
10. 不为尚不存在的第二个实现增加 trait、dyn dispatch 或 boxed callback。

## 15. 典型 lowering 路径

### 15.1 目录

| 层 | 表示 |
|---|---|
| DSL/HIR | `TocIntent`，包含层级范围、样式和是否显示页码 |
| MIR | Word field plan，保存 instruction、dirty 和 cached result 策略 |
| LIR | field XML 与 settings 中的 update-fields 设置 |
| Word | 打开或显式更新域后计算页码和目录结果 |

### 15.2 表格宽度与合并

| 层 | 表示 |
|---|---|
| DSL/HIR | typed layout、table/column preferred width、单元格 row span 与 column span |
| MIR | `Auto|Twips|PercentFiftieths` width plan、已验证的矩形 Word grid 与 continuation 计划 |
| LIR | schema-ready `tblW`/`tblLayout`/可选 `tcW`、gridSpan、vertical merge restart/continue |

当前 v0.11 已贯通上述表示，并确定性生成 `w:tblW`、`w:tblLayout`、`w:gridCol`、可选 `w:tcW`/`w:gridSpan` 与 `w:vMerge w:val="restart|continue"`。普通全绝对 fixed table 保持原有输出结构；mixed-width merge 不伪造 preferred cell width。


### 15.3 图片

| 层 | 完整目标表示 | 当前 v0.3 inline image 切片 |
|---|---|---|
| DSL/HIR | Asset、语义尺寸、alt text、inline/float 意图 | `image(source, size: (width, height), alt)`；HIR 用 `HirAssetId` 引用文档级 `AssetCatalog`，不读取字节 |
| MIR | ResourceHandle、去重结果、Word 尺寸和锚定计划 | `DrawingParagraph` + `ImageResourceCatalog`；资产 seam 在此读取；PNG/JPEG 按格式、摘要与字节去重；绝对长度确定性换算为 EMU |
| LIR | media part、relationship、DrawingML/WordprocessingDrawing 节点 | `InlineImage` + `WordImage`；规划 `/word/media/imageN.{png,jpg}`、content type、主文档 image relationship 和局部 `rId` |
| Emitter | schema 合法的 drawing/anchor 序列 | 输出 `w:drawing/wp:inline/a:graphic/pic:pic`，写入显式 extent、唯一 `wp:docPr/@id`、alt text 与 `r:embed` |

当前切片仅接受 PNG/JPEG、显式正数绝对宽高、block-level inline placement 和必填 alt text。float/anchor、crop、rotation、effects、caption、SVG/GIF/动画、外部 URL、自动 DPI/纵横比推导均返回稳定诊断，绝不静默降级。`Compiler::build_with_assets` 注入 `AssetStore`；无资产 seam 的 `build` 遇到图片时失败且不写输出。

### 15.4 批注

| 层 | 完整目标表示 | 当前 v0.15 legacy comment 切片 |
|---|---|---|
| DSL/Core | comment range、thread、author、reply、status | `[[comment(author:, initials:) [anchor] { body }]]`；main story、同段非空 anchor、非空 body；拒绝嵌套与其他 story |
| HIR | comment annotation、author reference、body flow、parent/status/time | typed `HirCommentId`；author/initials；anchor inline content；独立 `HirFlowId` body |
| MIR | story anchor、ID 作用域、作者表和 profile 选择 | typed `MirCommentId`；独立 comments story；`CommentStart`/`CommentEnd` run-boundary events |
| LIR | comments、commentsExtended、commentsIds、people 部件及关系和 MC 声明 | `WordComments` + `WordComment`；稳定 `w:id = 0..`；仅 legacy `comments.xml`、main relationship、content type 和 body-local image relationships |
| Emitter | profile 对应的 marker、reference、body 与扩展部件 | `w:commentRangeStart/End` + 紧随其后的 `w:commentReference`；`w:comment@author/@initials` 与 block body |

当前切片不生成 `w:date`，不支持 reply/thread、resolved、people、commentsExtended、commentsIds、commentsExtensible、reaction 或 durable ID。现代批注仍是单独的 Word 365 profile 扩展，不从 legacy 数据伪造。

### 15.5 插入与删除修订

| 层 | 完整目标表示 | 当前 v0.16 insertion/deletion 切片 |
|---|---|---|
| DSL/Core | 内容、move、属性和表格修订；author/session/time | `[[revision(kind: insert\\|delete, author:, date:) [content]]`；main story、同段非空 range；拒绝 nested 与非文本 inline construct |
| HIR | `RevisionMetadata` + typed content/property revision | `HirRevisionId` catalog 保存 kind/author/date；`RevisionRange` 保存 inline content |
| MIR | containing story、wrapper/property plans、merge barrier | `MirRevisionId` catalog + `RevisionStart`/`RevisionEnd` run-boundary events |
| LIR | schema-ready tracked-change wrappers 与合法 ID | `WordRevision`；源码顺序稳定分配 `w:id = 0..`；author/date 已做 XML 字符校验 |
| Emitter | `w:ins`/`w:del`、move 与 property-change XML | insertion 内写 `w:t`；deletion 内写 `w:delText`；run properties 与 `xml:space` 保持不变 |

该切片只持久化已有 insert/delete markup，不自动启用 `w:settings/w:trackRevisions`。后续编辑跟踪是独立 document policy。moveFrom/moveTo、`*PrChange`、`cellIns`/`cellDel`/`cellMerge`、rsid、接受/拒绝修订和现代协作 metadata 尚未开放。

### 15.6 Section

| 层 | 表示 |
|---|---|
| DSL/HIR | 包围内容的逻辑 section |
| MIR | section boundary、页面规格、页眉页脚引用计划 |
| LIR | 段落 sectPr、body 最终 sectPr、header/footer relationships |

### 15.7 交叉引用

| 层 | 表示 |
|---|---|
| DSL/HIR | `SymbolRef` |
| MIR | 合法化后的 bookmark 名与 REF/PAGEREF field plan |
| LIR | bookmark markers 与 field XML |

### 15.8 未知扩展

| 层 | 表示 |
|---|---|
| DSL/HIR | 显式 unchecked request 与 reason |
| MIR | 已标记污染状态的 extension plan |
| LIR | raw subtree、属性或部件，以及明确的 relationship/content type |
| Emit | 只有 `AllowUnchecked` 策略才允许输出 |

### 15.9 Round-trip 未知节点

| 阶段 | 行为 |
|---|---|
| Parse | 将未知 subtree 保存为 `PreservedOpaque` |
| Projection | 只投影实现认识的 Word 结构 |
| Edit | 修改明确选择的已知节点 |
| Lower | 将 opaque anchor 放回原相对位置 |
| Emit | 未修改 opaque 内容保持原始字节 |

## 16. 验证策略

### 16.1 HIR 验证

- 名称和符号全部解析；
- 样式类型引用正确；
- 无样式继承环；
- range 起止合法且位于同一 story；
- 表格 span 不越界；
- section 结构合法；
- 资源引用存在；
- 内容控件绑定引用存在；
- 不包含低层 QName、部件名或 `rId`。

### 16.2 MIR 验证

- 每项功能已有 capability decision；
- 不存在未处理的 unsupported；
- fallback 均进入 manifest；
- 表格已正规化为合法网格，且 occupancy slot 数不超过 1,000,000；
- 每个单元格有终止段落；
- story 间引用规则合法；
- bookmark/comment/drawing/numbering ID 作用域正确；
- section 和 header/footer 计划闭合；
- 单位已类型化且没有溢出；
- 没有 XML QName、OPC path 或最终 relationship ID。

### 16.3 LIR 验证

- Part URI 合法且唯一；
- relationship source/target 合法；
- internal relationship 无悬空；
- content type override/default 无歧义；
- XML 父子内容模型正确；
- XML 子元素顺序正确；
- 属性属于相应元素且 lexical value 合法；
- Strict/Transitional namespace family 一致；
- 扩展命名空间具有正确 MC 声明；
- unchecked site 全部进入 conformance state。

### 16.4 Emit 验证

- 同一 LIR 和确定性配置产生同一逻辑包；
- XML 始终 well-formed；
- ZIP entry 无路径穿越；
- `[Content_Types].xml` 覆盖所有部件；
- `.rels` 中无重复 ID；
- 输出可被独立 OPC/OOXML validator 打开；
- 固定 Word 环境可以打开并保存；
- round-trip 未知内容满足原样保存要求。

## 17. 首个垂直切片

首个实现应贯通完整管线，而不是先堆积大量互不连接的节点类型。

建议首个切片包含：

1. metadata（当前 v0.5 narrow slice 已贯通 typed Surface/HIR/MIR、package-root Core Properties relationship、`docProps/core.xml`、content type 与确定性 emitter）；
2. typed section（当前 v0.17 在 v0.7 多 section Surface/Core/HIR/MIR/LIR 基础上支持 A4、统一绝对页边距、等宽栏数、`nextPage` 边界和 typed section line-numbering plan，并按 OOXML 内容模型分别落到非末节段落 `w:pPr/w:sectPr` 与末节 `w:body/w:sectPr`）；
3. paragraph、heading 和 text（当前 v0.17 已把 v0.9 基础扩展为 alignment/direction/outline、物理与字符单位缩进、段前段后与三种行距、分页、tabs、borders/shading、grid/line-number/hyphenation 和 CJK typography；Core/HIR 保留 typed 意图，MIR 合法化 Word 单位，paragraph style 复用相同 format，LIR 按 `CT_PPr` 次序确定性生成并保留 explicit false）；
4. paragraph/character style、theme 与字符格式（当前 v0.17 已贯通 paragraph/character 两类 typed style catalog、`styles.<name>` 上下文解析与 `span(style:)`；font family 为 ascii/highAnsi/eastAsia/complexScript 四槽 literal/theme intent，覆盖中文字号、scale/spacing/position/kerning、underline color/highlight 与 Word Font 对话框标准 effects；paragraph style 复用完整 `ParagraphFormat`；LIR 按 `CT_RPr`/`CT_PPr` 次序确定性写 `styles.xml`/`document.xml`）；
5. 简单列表；
6. 表格（当前 v0.25 在 v0.24 lossless table/header/row/cell body grammar、有限控制流、rich block cell、row/cell SDT 与 occupancy 上限基础上，进一步贯通 table/row/cell typed 直接格式；Core/HIR/MIR/LIR 继续只保存静态表格，MIR 独占 width/occupancy/twips 正规化，LIR/emitter 按 schema 内容模型生成 `tblPr/trPr/tcPr`）；
7. inline image；
8. PAGE 与 TOC field plan；
9. header/footer story（当前 v0.12 已贯通六槽语法、独立 HIR flow/MIR story、跨节继承、first/even settings、局部图片关系和确定性 header/footer parts）；
10. footnote/endnote story（当前 v0.13 已贯通 inline typed reference、独立 HIR flow/MIR story、分种类 ID、separator、parts/relationships/content types 与确定性 emitter）；
11. minimal Word Transitional package；
12. schema、relationship、content type 和 ZIP 验证。

完成该切片后，再依次加入：

1. auto/percent/autofit 复杂宽度（当前 v0.11 已完成）；
2. header/footer story（当前 v0.12 已完成）；
3. footnote/endnote story（当前 v0.13 已完成）；
4. bookmark、REF/PAGEREF 和 range 模型（当前 v0.14 已完成）；
5. legacy comment range/body/part（当前 v0.15 已完成）；
6. insertion/deletion revision range（当前 v0.16 已完成）；
7. typed floating textbox、anchor/wrap/locks 与独立 textbox story（当前 v0.17 已完成；其他 floating shape/drawing 仍待实现）；
8. SDT 和 custom XML（当前 v0.18 已贯通 inline/block/table-row/table-cell 四种 placement、14 种 typed kind、确定性 ID、全部既有 story、Custom XML store parts/relationships/content types，以及按需 `w14`/`w15` MCE；round-trip preserve 与任意低层扩展仍待实现）；
9. 参数化文档纯前端（当前 v0.22 已贯通 typed callable、统一 `TypedExprPlan` lowering/cache、闭区间整数 range、单名有界 list comprehension、词法 shadow、顶层 binding 内函数调用，以及共享 collection/iteration/call budget）；
10. v0.23 `enum`/`option` 与静态穷尽 `match`（当前已贯通 nominal type、JSON string/null/missing/default 归一化、expression/block match、`??`/`?.`、全部既有 story 的 selected-arm expansion，并保持所有临时前端状态在 Core 前消失）；
    - 私有 `TypeCatalog` 封装 nominal enum/option 解析与 host/default 归一化；私有 `ResolvedMatchPlan` 统一 expression/block match 的 pattern resolve、穷尽性、不可达检查、arm binding 类型和运行期 arm 选择。
    - `ResolvedMatchPlan` 的 interface 只暴露已解析 arm、arm-local binding type 与确定性 `select(value)`；expression evaluator 和 block expansion planner 不各自实现第二套 matcher。
    - JSON enum string/null/missing/default 规则在 host validation seam 闭合；进入 expansion 后只存在 validated enum/none value。未选 arm 不执行且不消耗 expansion/call/collection budget。
11. v0.24 动态 table row/cell grammar（当前已完成）；
    - table body 与 legacy `header:`/`rows:` 参数互斥；body 中 header 最多一个且必须位于所有实际展开 row 之前。table context 接受 header/row/control，row context 接受 cell/control，cell 可用 inline shorthand 或 rich block body。
    - `ExpansionContext`、`ExpandedSyntaxNode` 和 `(ExpansionId, SourceSpan)` 统一复用 typed evaluator、match selection、词法 shadow 与预算；选定 table-item/row-item 在 Surface lowering 消费后不进入 Core。
    - 结果汇入既有 Core/HIR/MIR table 类型、row/cell content-control 链和 `NormalizeTables` occupancy/width planner；matrix 分配前 checked 乘法并限制 1,000,000 slot。header-only 空循环合法，无 header 的零语义行和所有非法 placement/span/grid 均保持 no-write。
12. v0.25 table/row/cell 标准直接格式（当前已完成）；
    - table 支持 alignment、indent、direction、cell spacing、default margins、六边 borders 与 shading；row 支持 exact/at-least height 和 allow-split，header placement 固有地生成 repeat-header；cell 支持 margins、含对角线的 borders、shading、vertical alignment、六值 text direction、wrap 与 fit-text。
    - Core/HIR/MIR/LIR 使用各层独立 typed format；共享 paragraph border/shading/text-direction 值域而不共享节点类型。MIR 把长度正规化为 twips并把起始 cell format 传播到 vertical continuation；`allow_split`/`wrap` 只在 LIR emission seam 反向映射为 `cantSplit`/`noWrap`。
    - emitter 按 `CT_TblPr`/`CT_TrPr`/`CT_TcPr` 次序确定性生成，保留 explicit false；非法枚举、长度、空/未知/重复字段保持 no-write，有效输出通过 CLI generation、deterministic bytes 与 OOXML schema validation。
13. v0.26 page/section 标准版式（当前已完成）；
    - `page` 支持 A3/A4/A5/Letter/Legal/Tabloid、自定义宽高、portrait/landscape、uniform/four-side margins、header/footer distance、gutter 与 mirror margins；`columns` 同时支持旧整数简写和 count/spacing/separator record，栏数上限按 Word 为 45。
    - Core/HIR/MIR/LIR 各自拥有 typed `SectionFormat`/page/column 值；MIR 独占 twips 与 landscape preset 正规化，LIR/emitter 按 `CT_SectPr` schema 顺序保留 explicit false。legacy XML、custom/preset page、invalid no-write、deterministic CLI 和 OOXML validation 均有覆盖。
14. 多级 numbering/list 与编号格式；
15. 自定义 style 继承、table/numbering style 与完整 theme；
16. image/figure crop、rotation、effects、caption 与浮动放置；
17. Word 365 扩展；
18. round-trip preserve；
19. Expert Typed 接口；
20. Unchecked 接口。

该顺序的目的不是限制最终能力，而是尽早验证三层 IR、PartGraph、RelationshipGraph、typed XML 和 Emitter 的接口是否足够深。

## 18. 架构红线

1. DSL AST、HIR、MIR、LIR 必须是不同类型。
2. HIR/MIR 不出现 QName、`rId` 和部件路径。
3. LIR 不做 fallback 和语义推断。
4. Emitter 不修复上游错误。
5. 不实现自己的分页引擎。
6. 不把样式全部扁平化为直接格式。
7. 不用通用字符串保存长度、颜色、枚举、ID、QName 和关系类型。
8. 不静默丢弃或降级。
9. 标准低层操作仍然 typed/validated；只有未知内容是 unchecked。
10. Rust `unsafe` 只用于内存安全，不用于格式风险。
11. Round-trip 不承诺恢复作者高层意图。
12. relationship 使用 handle，最终阶段才生成 `rIdN`。
13. 各层使用独立 arena 和 typed ID。
14. 未知 XML 不在序列化后通过字符串补丁插入。
15. 没有第二个真实 adapter 时不创建公共 trait seam。
16. create-new 与 round-trip-preserve 的入口和保证必须分离。
17. evaluator 必须保持无 I/O、无环境读取和有界求值；`params`、host values、`let`、callable 参数、函数/组件声明与调用、临时 enum/option value、match binding、表达式、插值、条件、match、循环和 `ExpansionId` 不得进入 typed Core/HIR/MIR/LIR。
