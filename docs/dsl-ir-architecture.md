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
    CORE[Core AST]
    HIR[HIR: DocumentIntent]
    MIR[MIR: WordPlan]
    LIR[LIR: PackagePlan]
    DOCX[(DOCX)]

    DSL --> CST
    CST --> SURFACE
    SURFACE --> CORE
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



当前 v0.9 direct paragraph-formatting slice 在同一个 paragraph seam 上贯通：

```text
Surface paragraph arguments
  -> Core ParagraphFormat<Length, Decimal, CascadeBool>
  -> HIR Paragraph.direct
  -> MIR WordParagraphFormat<Twips, Multiple240>
  -> LIR WordParagraphFormat
  -> ordered w:pPr children
```

- `style` reference、outline level、numbering reference 是 paragraph 的结构属性；alignment、indentation、spacing、pagination flags 与 tab stops 聚合在 `direct` 中。二者不得塞进无类型 property bag。
- Core/HIR 保留 `start`/`end` 逻辑方向、绝对长度单位、line-spacing rule 与省略/真/假的级联区别。MIR 才合法化为 twips、`auto|exact|atLeast` 和 Word 枚举。
- Heading 的 `keep_with_next`/`keep_together` 与普通段落的 pagination flags 复用同一个 typed format，不建立 heading-only 布尔字段。explicit paragraph 的 `false` 继续保留到 LIR，emitter 写 `w:val="0"`。
- LIR emitter 遵守 `CT_PPrBase` 次序：style → keeps → page break → widow control → numbering → tabs → spacing → indentation → justification → outline；`sectPr` 仍由 `CT_PPr` 扩展位置最后写入。
- 当前 Surface 只在显式 `paragraph(...)` 开放这些直接格式参数。prose、heading、list item 与 table-cell paragraph 仍使用各自的语义默认值；不得把未开放参数静默传播到错误节点。


### 5.4 行内节点

```text
Inline =
    Text
  | StyledSpan
  | Link
  | CrossReference
  | Field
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

DSL 名称在 Core AST → HIR 时解析为 `SymbolId`。合法化为 Word 书签名称、处理长度限制和冲突属于 MIR 职责。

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

### 6.7 Field lowering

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


### 6.8 Range lowering

MIR 将嵌套 inline tree 正规化为段落内的有序 atom tape，并保存独立 range/event：

```text
ParagraphPlan {
    atoms: InlineAtomList,
    events: RangeEventList,
    properties: ParagraphPropertyPlan,
}
```

所有 range 边界合并后统一切分 run，避免批注、书签、超链接和格式 span 各自重复切分文本。

### 6.9 资源 lowering

- 图片按内容、媒体类型和共享语义规划去重；
- OLE、ActiveX 和嵌入包默认保持独立部件；
- 计算图片目标尺寸；
- 选择 inline 或 anchor；
- 保存替代文本；
- 保存外部链接意图，但不读取外部目标；
- 使用 `ResourceHandle`，不分配最终媒体路径或 `rId`。

### 6.10 Typed unit

HIR 可以保存毫米、英寸、磅、百分比和自动值。MIR 使用 Word 领域量纲：

```text
Twips(i32)
HalfPoints(u16)
Emu(i64)
PercentFiftieths(i32)
AngleSixtiethDegrees(i32)
```

单位转换集中在一个模块中。每次不可逆舍入都可产生诊断。禁止在 lowering 代码中散布裸乘法常量。

### 6.11 MIR 不允许出现的内容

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

### 15.4 现代批注

| 层 | 表示 |
|---|---|
| DSL/HIR | comment range、thread、author 和 reply |
| MIR | story anchor、ID 作用域、作者表和 profile 选择 |
| LIR | comments、commentsExtended、commentsIds、people 部件及关系和 MC 声明 |

### 15.5 Section

| 层 | 表示 |
|---|---|
| DSL/HIR | 包围内容的逻辑 section |
| MIR | section boundary、页面规格、页眉页脚引用计划 |
| LIR | 段落 sectPr、body 最终 sectPr、header/footer relationships |

### 15.6 交叉引用

| 层 | 表示 |
|---|---|
| DSL/HIR | `SymbolRef` |
| MIR | 合法化后的 bookmark 名与 REF/PAGEREF field plan |
| LIR | bookmark markers 与 field XML |

### 15.7 未知扩展

| 层 | 表示 |
|---|---|
| DSL/HIR | 显式 unchecked request 与 reason |
| MIR | 已标记污染状态的 extension plan |
| LIR | raw subtree、属性或部件，以及明确的 relationship/content type |
| Emit | 只有 `AllowUnchecked` 策略才允许输出 |

### 15.8 Round-trip 未知节点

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
- 表格已正规化为合法网格；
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
2. typed section（当前 v0.7 narrow slice 已贯通多 section Surface/Core/HIR/MIR/LIR；支持 A4、统一绝对页边距、等宽栏数和 `nextPage` 边界，并按 OOXML 内容模型分别落到非末节段落 `w:pPr/w:sectPr` 与末节 `w:body/w:sectPr`）；
3. paragraph、heading 和 text（当前 v0.9 narrow slice 已贯通显式 paragraph 的 alignment、逻辑缩进、段前段后与三种行距规则、四个分页开关和 typed tab stops；Core/HIR 保留语义意图，MIR 合法化 Word 单位，LIR 按 `CT_PPr` 顺序确定性生成，并保留显式 `false` 的级联覆盖）；
4. paragraph style、theme 与字符格式（当前可执行 narrow slice 已贯通 top-level typed theme/custom paragraph style、`styles.<name>` 段落引用、Core/HIR/MIR symbolic theme intent、LIR theme/styles parts、relationships/content types 与确定性 emitter；段落 style font 支持字体、字号、粗斜体、完整下划线枚举、上下标、删除线和着重号；inline sugar 支持 `**`/`*`/`__`/`^`/`~`/`~~` 并生成直接 run properties；暂不开放 character style、自定义继承、`next`、`link`）；
5. 简单列表；
6. 表格（当前 v0.11 已贯通 fixed/autofit、auto/absolute/percent table/column widths、typed cell record、row/column span、MIR occupancy/width plan 与 LIR/OOXML table plan）；
7. inline image；
8. PAGE 与 TOC field plan；
9. minimal Word Transitional package；
10. schema、relationship、content type 和 ZIP 验证。

完成该切片后，再依次加入：

1. auto/percent/autofit 复杂宽度（当前 v0.11 已完成）；
2. header/footer、脚注和尾注 story；
3. bookmark、REF/PAGEREF 和 range 模型；
4. 批注与修订；
5. SDT 和 custom XML；
6. floating drawing；
7. Word 365 扩展；
8. round-trip preserve；
9. Expert Typed 接口；
10. Unchecked 接口。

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
