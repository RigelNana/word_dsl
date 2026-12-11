# Word DSL 具体 IR 与 OOXML 抽象设计

> 状态：具体数据模型基线  
> 上层架构：[Word DSL / IR 分层架构设计](./dsl-ir-architecture.md)  
> 格式研究：[Word 与 OOXML 研究文档](./word-ooxml-research.md)
> 语言基线：[Word DSL 语言设计](./dsl-language-design.md)  
> Rust 规范：[Rust 编码规范](./rust-coding-guidelines.md)

## 1. 本文解决的问题

上层架构已经确定：

```text
DSL Source -> Lossless CST -> Surface AST -> Pure Frontend -> Core AST -> HIR -> MIR -> LIR -> DOCX
```

本文进一步确定：

1. 每层 IR 由哪些对象组成；
2. 内容、定义、引用、范围、资源和策略如何拆分；
3. 节点如何获得稳定身份；
4. HIR 如何正规化为 Word MIR；
5. MIR 如何映射到 OOXML 部件、关系和 XML；
6. 如何抽象完整 OOXML 词表，而不把 HIR/MIR 退化为 XML DOM；
7. Strict、Transitional、Microsoft 扩展和 OPC 固定词表如何统一；
8. 已知标准、专家低层能力、未知扩展和 round-trip opaque 内容如何共存。

本文是数据模型设计，不定义最终 DSL 语法，也不要求所有示意类型直接成为同名 Rust 类型。

## 2. 总体决策：IR 是多平面图，不是一棵万能树

任何一层文档 IR 都不应只有一棵内容树。Word 文档同时包含内容流、共享定义、跨节点引用、范围、资源、策略和来源信息。

每层都按六个正交平面组织：

```text
IR Document
├── Content Plane       内容与 story/flow
├── Definition Plane    样式、编号、主题、设置、数据定义
├── Reference Plane     符号、范围、ID 与关系引用
├── Resource Plane      图片、字体、嵌入对象、二进制部件
├── Policy Plane        profile、fallback、兼容性、隐私与安全策略
└── Provenance Plane    源码位置、lowering 来源、导入锚点与诊断路径
```

六个平面在各层的具体化过程：

| 平面 | HIR | MIR | LIR |
|---|---|---|---|
| Content | section、block、inline、逻辑 flow | Word story、段落 atom tape、表格网格 | XML 部件与有序 XML 子树 |
| Definition | 语义样式、主题意图、数据源 | Word 样式图、编号、主题、settings plan | styles.xml、numbering.xml、theme、settings 部件 |
| Reference | SymbolRef、Range、AssetRef | typed handle、ID domain、range event | `w:id`、关系 handle、最终 lexical ID |
| Resource | Asset | ResourcePlan、共享策略、放置计划 | media/font/embedding part 与 relationship |
| Policy | locale、profile 请求、fallback policy | capability decision、compatibility plan | conformance、MC、命名空间与 content type |
| Provenance | SourceSpan、OriginId | HIR→MIR origin map | MIR→LIR origin map、opaque anchor |

这六个平面可以独立演进，但通过 typed ID 连接。禁止以字符串路径在平面之间查找对象。

### 2.1 v0.24 Pure Frontend 边界

参数化文档的 host value、nominal type、求值环境、typed expression/match plan、callable catalog、table/row grammar context 和展开身份不属于任一文档 IR 平面。v0.24 在 Surface 与 typed Core 之间维持一个纯前端 seam：

```text
Surface declarations + borrowed InputValues
  -> nominal TypeCatalog + recursive parameter-schema validation
  -> enum string / option null-missing-default normalization
  -> callable signature catalog
  -> TypedExprPlan + ResolvedMatchPlan lowering
  -> acyclic call-graph and return-type validation
  -> cached, budgeted scalar/list/record/enum/option/range/function/comprehension evaluation
  -> finite context-aware if/match/for/component expansion plan
  -> instantiated blocks/inline/table items/row items + scalar constructor values
  -> Core AST
```

当前临时值模型与展开结果在概念上是：

```text
InputValue =
    String | Bool | CheckedI64 | ExactDecimal
  | Enum { type_name, variant }
  | Option(Optional<Box<InputValue>>)
  | List<Vec<InputValue>>
  | Record<Vec<(FieldName, InputValue)>>

TypeCatalog {
    enums: Name -> OrderedSet<Variant>,
}

ResolvedMatchPlan {
    scrutinee_type: Enum(Name) | Option<T>,
    arms: Vec<(ResolvedPattern, Optional<ArmBindingType>)>,
}

CallableCatalog {
    functions: Name -> (TypedParameters, ReturnType, SurfaceExpression),
    components: Name -> (TypedParameters, InlineOrBlocks, SurfaceBody),
    graph: AcyclicCallGraph,
}

TypedExprPlan {
    type: InputType,
    origin: SourceSpan,
    node:
        Literal | NameAndMembers | List | Record | InclusiveRange
      | Conditional | Match | Unary | Binary | FunctionCall | ListComprehension
}

Evaluation {
    interpolations: Map<(ExpansionId, SourceSpan), CanonicalText>,
    constructor_values: Map<(ExpansionId, SourceSpan), InputValue>,
    expansions: Map<(ExpansionId, SourceSpan), Vec<ExpandedSyntaxNode>>,
    inline_expansions: Map<(ExpansionId, SourceSpan), ExpandedInline>,
}

ExpansionContext = Blocks | Table | TableRow
ExpandedSyntaxNode { syntax: SurfaceNode, instance: ExpansionId }
ExpandedBlock       { syntax: SurfaceBlock, instance: ExpansionId }
ExpandedTableItem   { syntax: HeaderOrRowOrControl, instance: ExpansionId }
ExpandedTableRowItem { syntax: CellOrControl, instance: ExpansionId }
ExpandedInline      { syntax: SurfaceInlineSequence, instance: ExpansionId }

- 参数 schema 递归组合同质 `list<T>`、单层 `option<T>`、nominal enum 与封闭结构 record；host JSON object/array 保留源码顺序和每一层重复 key 供诊断，校验成功的 record 再按 schema 字段顺序规范化。enum JSON string 校验为携带 type identity 的 variant；JSON null、缺失字段和 default 在 option seam 按明确优先级归一化。decimal 是最多 38 位 scale 的 `i128` coefficient，不允许二进制浮点进入确定性边界。
- `InputValues` 被借用且不由编译器修改。循环、comprehension、match arm 与 callable 参数只存在于 evaluator 的 lexical environment；成员解析按 comprehension/callable/match/loop locals、top-level `let` bindings 和显式 `params.name` 入口执行，内层同名 local 临时 shadow 外层。
- `TypeCatalog` 从全部 enum 声明一次建立，供参数 schema、record field、callable signature、expression lowering 和 match planning 共用；同名 type、重复/未知 variant、nested option 与 host enum/null 错误均在 Core 前聚合。callable catalog 再为 `fn`、`blocks component` 与 `inline component` 建立 typed signature，供顺序 `let` 调用；binding 类型确定后执行参数绑定、context、返回类型和统一 DAG 校验。
- 每个 Surface expression 只由 `frontend/expression.rs` lowering 为一种 `TypedExprPlan`；expression/block match 共用 `ResolvedMatchPlan` 的 pattern resolve、穷尽/不可达检查、arm binding 类型与 `select(value)`。静态 callable 验证、expression evaluator 与 block expansion planner 不维护第二套 token/type/pattern 语义。
- list comprehension 的 iterable 在外层 scope 求值，element/filter 共享单一 lexical local；只接受 `list<T>` 与 bool filter，空输入产生空 list，输出保持输入顺序。当前 range 是非负整数字面量闭区间。enum/option match 只执行选中 arm；`??` 惰性执行 fallback，`?.` 对 optional record field 保持单层 option。
- 每次 `for` 迭代和 component 调用获得唯一 `ExpansionId`。它与原始 `SourceSpan` 组成实例 key，避免重复 CST/component body 的插值、条件、match 和动态 constructor 值互相覆盖；block match 的 selected arm 产生 context 允许的既有节点 sequence，未选 arm 不执行、不占展开/调用/集合预算。
- `ExpansionContext` 将控制流结果限制为普通 block、table item 或 table-row item。动态 table body 只能展开出 header/row/control；header/row body 只能展开出 cell/control；cell block body 再进入普通 block context。三种视图共用一个 `ExpandedSyntaxNode` 存储和 evaluator，不维护平行语义。
- inline component 在实例切换后递归进入既有 typed inline lowering，保留 strong/span/bookmark/comment/revision/note/content-control 等结构；它不是字符串宏。block component 产生已有 Surface block instance；两者都不增加 Core `Call` 节点。
- Core/HIR/MIR/LIR 的 Content、Definition、Reference、Resource、Policy、Provenance 六平面均不增加 params、host value、binding、callable、enum/option 临时值、typed expression/match plan、interpolation、condition、comprehension、loop、table grammar context 或 `ExpansionId` 节点。后端不能重新求值、读取宿主环境或根据 emitter 状态改变分支。
- 前端分别限制 scalar token expression 512 个节点、递归/generated collection item 与总循环/comprehension 步数 100,000、活动控制流展开深度 128、展开节点 50,000、callable 1,024 个、单 callable 参数 64 个、调用图边 10,000 条、总调用 100,000 次和活动调用深度 128，并以稳定 diagnostic code/source span 聚合 schema、nominal type、pattern、名称、kind、类型、递归、溢出和预算错误；存在错误时不构造 Core，也不写 package。
- v0.24 已保持该边界：动态 table row/cell 先实例化为有限 Surface table 内容，再进入既有 Core/HIR/MIR occupancy 与 width planning。legacy `header:`/`rows:` 与 body 互斥，header placement、零语义行和结构参数在 Surface → Core 闭合；文档 IR 只看到最终静态表格。

## 3. 公共基础类型

### 3.1 每层使用独立 ID 域

```text
HirNodeId(u32)
HirFlowId(u32)
HirStyleId(u32)
HirSymbolId(u32)
HirAssetId(u32)

MirNodeId(u32)
StoryId(u32)
MirStyleId(u32)
NumberingDefId(u32)
ResourceId(u32)

LirNodeId(u32)
PartHandle(u32)
RelationshipHandle(u32)
QNameId(u32)
```

即使底层表示都使用 `u32`，Rust 类型也必须不同。禁止跨层复用同一个 ID；lowering 通过显式映射关联来源和结果。

### 3.2 Source 与 Origin

```text
SourceSpan {
    source: SourceFileId,
    start: ByteOffset,
    end: ByteOffset,
}

OriginId(u32)

Origin =
    Source(SourceSpan)
  | Generated(GenerationReason)
  | Imported(ImportedNodeId)
  | Opaque(OpaqueId)
```

一个 MIR/LIR 节点可以有多个来源，例如一个 Word run 由多个相邻 HIR 文本节点合并而来：

```text
OriginSet = SmallList<OriginId>
```

### 3.3 Lowering map

```text
LoweringMap<FromId, ToId> {
    forward: MultiMap<FromId, ToId>,
    reverse: MultiMap<ToId, FromId>,
}
```

用途：

- 把底层验证错误映射回 DSL；
- 调试节点拆分与合并；
- round-trip selective edit；
- 生成解释性 manifest；
- 比较不同 lowering 版本的结构变化。

### 3.4 文本与字符串

不同字符串不得统一为裸 `String`：

```text
TextValue
StyleName
SymbolName
BookmarkName
LanguageTag
MimeType
PartName
NamespaceUri
RelationshipTypeUri
FieldInstructionText
ExternalUri
```

正文文本需要保留：

- Unicode 标量；
- 原始逻辑顺序；
- 必要的前后空格；
- `xml:space="preserve"` 的派生条件；
- soft hyphen、non-breaking hyphen、tab 和 break 的结构差异。

### 3.5 量纲

HIR 量纲：

```text
Length =
    Millimeters(Rational)
  | Centimeters(Rational)
  | Inches(Rational)
  | Points(Rational)
  | Percent(Rational)
  | Auto
```

MIR 量纲：

```text
Twips(i32)
HalfPoints(u16)
Emu(i64)
PercentFiftieths(i32)
AngleSixtiethDegrees(i32)
```

LIR 不接收裸整数，而接收带 schema 类型的值：

```text
SchemaValue::Twips(Twips)
SchemaValue::HalfPoints(HalfPoints)
SchemaValue::Emu(Emu)
```

## 4. HIR 总体结构

### 4.1 顶层 Document

```text
hir::Document {
    metadata: Metadata,
    defaults: DocumentDefaults,
    theme: ThemeIntent,
    styles: StyleCatalog,
    sections: SectionList,
    flows: FlowArena,
    regions: RegionCatalog,
    notes: NoteCatalog,
    annotations: AnnotationCatalog,
    symbols: SymbolTable,
    assets: AssetCatalog,
    custom_data: CustomDataCatalog,
    mail_merge: Optional<MailMergeIntent>,
    policies: DocumentPolicyIntent,
    origins: OriginTable,
}
```

具体设计对上层架构中的 `Block::Section` 作出收敛：**section 是 Document 的顶层有序列表，不是任意可嵌套 block**。没有显式 section 时，Core AST → HIR 创建一个隐式默认 section。

当前 v0.5 narrow slice 将该平面的可执行子集收窄为 `title`、有序 `authors` 和 `language`。Surface 阶段完成形状、重复项与 BCP 47 lexical validation；HIR 保留 typed text/provenance，MIR 形成 `CorePropertiesPlan`，LIR 形成可直接序列化的 `CoreProperties` part body。该 part 只在 metadata 存在时加入 `PartGraph`，由 package root relationship 指向 `/docProps/core.xml`，并同步登记 content type；无 metadata 时 package graph 与序列化字节均不变化。Extended/Custom Properties 仍属于后续切片。

理由：

- Word section 不允许任意树状嵌套；
- page setup、页眉页脚和页码都以 section 为作用域；
- 表格、脚注和文本框内不能任意创建新的主文档 section；
- 顶层 section 列表能在 MIR 中稳定计算 `sectPr` 放置。

### 4.2 Section

```text
hir::Section {
    id: HirSectionId,
    content: HirFlowId,
    format: SectionFormat,
    header_footer: HeaderFooterBinding,
    page_numbering: PageNumberIntent,
    footnote_policy: NotePolicy,
    endnote_policy: NotePolicy,
    grid: Optional<DocumentGridIntent>,
    break_to_next: SectionBreakKind,
    title_page: bool,
    origin: OriginId,
}
```

```text
SectionFormat {
    page: PageIntent,
    columns: Optional<ColumnLayout>,
    line_numbering: Optional<LineNumberIntent>,
}

PageIntent = ConsumerDefault | Explicit(PageSetup)

PageSetup {
    size: Preset(A3|A4|A5|Letter|Legal|Tabloid) | Custom { width, height },
    orientation: Optional<Portrait|Landscape>,
    margins: PageMargins { top, right, bottom, left },
    header_distance: Length,
    footer_distance: Length,
    gutter: Length,
    mirror_margins: Optional<bool>,
}

ColumnLayout {
    count: ColumnCount<1..=45>,
    spacing: Optional<Length>,
    separator: Optional<bool>,
}
```

```text
SectionBreakKind =
    Continuous
  | NextPage
  | EvenPage
  | OddPage
  | NextColumn
```

最后一个 section 的 `break_to_next` 只作为语义默认值，不生成多余 section break。

当前 v0.26 可执行 `hir::Section` 子集保存 `content: HirFlowId`、独立 `SectionFormat`、`HeaderFooterBinding`、explicit flag 与 origin。`SectionFormat` 聚合 consumer-default/explicit page intent、可选 equal-column layout 和可选 line-numbering，而不是继续扩张 `Section::new` 的参数列表。`HeaderFooterBinding` 是 header/footer × default/first/even 的固定六槽数组，槽值为 `Inherit | Owned(HirRegionId)`；`RegionCatalog` 中每个 region 保存 kind、slot、独立 flow 与 origin。固定槽位和 typed records 使重复检测、遍历顺序、explicit-false 与继承语义不依赖哈希顺序。

### 4.3 Flow

Flow 是 HIR 中可复用的块级内容序列：

```text
hir::Flow {
    id: HirFlowId,
    blocks: List<HirBlockId>,
    origin: OriginId,
}
```

Flow 可用于：

- section 正文；
- 页眉页脚；
- 表格单元格；
- 脚注和尾注正文；
- 文本框；
- block content control；
- 批注正文。

Flow 本身不是 Word story。一个 HIR flow 在 MIR 中可能成为独立 story，也可能成为 table cell 或 content control 的内部内容。

当前 v0.12 已落实“一份 region 内容对应一份 flow”：section 正文先注册 flow，随后按 source order 注册 header/footer region flow；HIR 文档持有 `FlowArena` 和 `RegionCatalog`，section 不直接拥有 region blocks。HIR → MIR 必须恰好消费每个 owned region flow，kind/slot 不一致或 flow 多主均视为内部不变量错误。

当前 v0.13 把每个 note body 落为独立 `HirFlowId`：`hir::NoteCatalog` 按正文引用首次出现顺序保存 `{ kind: Footnote|Endnote, content: HirFlowId, origin }`，正文 inline 只保存 `NoteReference(HirNoteId)`。catalog 与 flow ownership 分离，因此 body 可以复用 paragraph/list/table/image lowering，而 reference 不复制正文。Core 阶段已拒绝空 body、header/footer 中的 note 与 note body 中的递归 note。

## 5. HIR 内容平面

### 5.1 Block

```text
hir::Block =
    Paragraph(Paragraph)
  | List(ListBlock)
  | Table(Table)
  | Figure(Figure)
  | Math(MathBlock)
  | Field(FieldBlock)
  | ContentControl(BlockContentControl)
  | CustomXml(CustomXmlBlock)
  | Break(BlockBreak)
  | Unchecked(UncheckedBlockRequest)
```

Heading、quote、caption 和 code paragraph 统一使用 `Paragraph`，通过 `ParagraphRole` 保留语义，避免复制段落属性模型。

```text
ParagraphRole =
    Body
  | Heading(OutlineLevel)
  | Quote
  | Caption(SymbolRef)
  | Code
  | Title
  | Subtitle
  | Custom(SemanticRoleName)
```

### 5.2 Paragraph

```text
hir::Paragraph {
    id: HirParagraphId,
    role: ParagraphRole,
    style: Optional<ParagraphStyleRef>,
    direct: ParagraphFormat,
    inlines: HirInlineSequenceId,
    numbering: Optional<ListParagraphIntent>,
    origin: OriginId,
}

ParagraphFormat {
    alignment: Optional<ParagraphAlignment>,
    direction: Optional<ParagraphDirection>,
    text_direction: Optional<ParagraphTextDirection>,
    outline_level: Optional<OutlineLevel>,
    indentation: ParagraphIndentation,
    spacing: ParagraphSpacing,
    pagination: ParagraphPagination,
    typography: ParagraphTypography,
    borders: ParagraphBorders,
    shading: Optional<ParagraphShading>,
    tabs: List<TabStop>,
}

ParagraphTextDirection =
    Horizontal
  | Vertical
  | BottomToTop
  | HorizontalRotated
  | VerticalRotated
  | VerticalLeftToRightRotated

ParagraphIndentation {
    start: Optional<Length>,
    start_chars: Optional<CharacterIndent>,
    end: Optional<Length>,
    end_chars: Optional<CharacterIndent>,
    first_line: Optional<Length>,
    first_line_chars: Optional<CharacterIndent>,
    hanging: Optional<Length>,
    hanging_chars: Optional<CharacterIndent>,
}

CharacterIndent = validated nonnegative decimal, exact hundredth-character

ParagraphSpacing {
    before: Optional<Length>,
    after: Optional<Length>,
    line: Optional<Multiple(PositiveDecimal) | Exact(Length) | AtLeast(Length)>,
}

ParagraphPagination {
    keep_with_next: CascadeBool,
    keep_together: CascadeBool,
    widow_control: CascadeBool,
    page_break_before: CascadeBool,
}

ParagraphTypography {
    snap_to_grid: CascadeBool,
    line_numbering: Optional<Include | Suppress>,
    hyphenation: Optional<Auto | None>,
    auto_space_latin_asian: CascadeBool,
    auto_space_asian_numbers: CascadeBool,
    kinsoku: CascadeBool,
    overflow_punctuation: CascadeBool,
    top_line_punctuation: CascadeBool,
    word_wrap: CascadeBool,
    adjust_right_indent: CascadeBool,
    contextual_spacing: CascadeBool,
    text_alignment: Optional<Auto | Top | Center | Baseline | Bottom>,
}

TabStop {
    position: Length,
    alignment: TabAlignment,
    leader: TabLeader,
}
```

当前 v0.17 slice 已按该边界贯通 explicit paragraph 与 paragraph style。Core/HIR 保留 length、hundredth-character、logical direction、line-spacing rule 和三态布尔；HIR → MIR 才换算 twips、character integer 与 Multiple240。physical/character indentation 同轴互斥，first-line 与 hanging 全族互斥；tab position 按 twips 排序去重。MIR/LIR `WordParagraphFormat` 直接覆盖 `CT_PPr`，heading 内建 keep intent 也复用该类型。

### 5.3 Inline sequence

```text
hir::InlineSequence {
    id: HirInlineSequenceId,
    items: List<HirInlineId>,
    origin: OriginId,
}
```

```text
hir::Inline =
    Text(TextRun)
  | Span(StyledSpan)
  | Hyperlink(Hyperlink)
  | CrossReference(CrossReference)
  | Field(FieldInline)
  | Bookmark(BookmarkRange)
  | Comment(CommentRange)
  | NoteReference(NoteReference)
  | Asset(InlineAsset)
  | Math(InlineMath)
  | Ruby(Ruby)
  | ContentControl(InlineContentControl)
  | Break(InlineBreak)
  | Tab(Tab)
  | Symbol(CharacterSymbol)
  | Unchecked(UncheckedInlineRequest)
```

### 5.4 TextRun

```text
TextRun {
    text: TextValue,
    character_style: Optional<CharacterStyleRef>,
    direct: CharacterProperties,
    language: Optional<LanguageIntent>,
    direction: Optional<TextDirectionIntent>,
    origin: OriginId,
}
```

文本保持逻辑顺序。RTL、bidi 和 complex-script 信息是属性，不通过反转字符串表达。

### 5.5 Span 与 Hyperlink

```text
StyledSpan {
    content: HirInlineSequenceId,
    character_style: Optional<CharacterStyleRef>,
    direct: CharacterProperties,
    origin: OriginId,
}

Hyperlink {
    target: LinkTarget,
    content: HirInlineSequenceId,
    tooltip: Optional<TextValue>,
    history: Optional<bool>,
    origin: OriginId,
}

LinkTarget =
    External(ExternalUri)
  | Symbol(HirSymbolId)
```

Hyperlink 是语义 wrapper。批注和书签仍使用独立 range，不依赖 wrapper 嵌套。

当前可执行 inline-formatting slice 先使用六个更窄的 typed wrapper（`Strong`、`Emphasis`、`Underline`、`Superscript`、`Subscript`、`Strikethrough`）承载嵌套 inline sequence 和 source origin。它们在 HIR → MIR 时统一折叠为 run properties；完整模型收敛到上面的 `StyledSpan.direct: CharacterProperties`，而不是长期维持平行的格式节点族。

当前 v0.14 narrow slice 用 `hir::Bookmark { symbol: HirBookmarkId, content: InlineSequence, origin }` 表示同段范围。wrapper 只保留语义边界，不意味着 OOXML marker 必须嵌套进某个 run；HIR → MIR 时它会变成独立 range events。

当前 v0.15 narrow slice 以 HIR inline `CommentRange { comment: HirCommentId, content, origin }` 保留 anchor，以 catalog `Comment { author, content: HirFlowId, origin }` 拥有 body flow；author 持有姓名与可选 initials。它不把 anchor marker、OOXML 数值 ID 或 part path 提前带入 HIR。

```text
CharacterProperties {
    bold: Optional<bool>,
    italic: Optional<bool>,
    underline: Optional<UnderlineIntent>,
    baseline: Optional<BaselinePosition>,
    strikethrough: Optional<bool>,
    emphasis_mark: Optional<EmphasisMark>,
}

BaselinePosition = Normal | Superscript | Subscript
EmphasisMark = None | Dot | Comma | Circle | UnderDot
```

`UnderlineIntent` 保留 Word 支持的 `none`、single/words/double/thick、dot/dash、wave 及 heavy 变体；不得在 HIR 中压成一个布尔值。inline `__...__` 只是 `Single` 的便捷写法，样式属性仍可选择完整枚举。上下标共享一个 `BaselinePosition`，从类型上排除同一 run 同时为 superscript 和 subscript。

### 5.6 List

```text
ListBlock {
    id: HirListId,
    kind: ListKind,
    style: Optional<ListStyleRef>,
    start: Optional<PositiveInteger>,
    items: List<ListItem>,
    origin: OriginId,
}

ListItem {
    content: HirFlowId,
    children: List<HirListId>,
    origin: OriginId,
}

ListKind =
    Ordered(NumberFormatIntent)
  | Unordered(BulletIntent)
```

HIR 不包含 `abstractNumId`、`numId` 或 `ilvl`。

### 5.7 Table

```text
hir::Table {
    layout: Optional<TableLayoutIntent>,
    width: Optional<PreferredWidthIntent>,
    columns: List<PreferredWidthIntent>,
    format: TableFormat,
    header: Optional<TableRow>,
    rows: List<TableRow>,
    origin: OriginId,
}

TableFormat {
    alignment: Optional<Start | Center | End>,
    indent: Optional<Length>,
    direction: Optional<Ltr | Rtl>,
    cell_spacing: Optional<Length>,
    cell_margins: Optional<CellMargins>,
    borders: TableBorders,
    shading: Optional<ParagraphShading>,
}

TableRow {
    cells: List<TableCell>,
    format: TableRowFormat {
        height: Optional<AtLeast(Length) | Exact(Length)>,
        allow_split: Optional<bool>,
    },
    control: Optional<ContentControlProperties>,
    origin: OriginId,
}

TableCell {
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    content: List<Block>,
    format: TableCellFormat {
        margins: Optional<CellMargins>,
        borders: TableCellBorders,
        shading: Optional<ParagraphShading>,
        vertical_alignment: Optional<Top | Center | Bottom>,
        text_direction: Optional<ParagraphTextDirection>,
        wrap: Optional<bool>,
        fit_text: Optional<bool>,
    },
    control: Optional<ContentControlProperties>,
    origin: OriginId,
}
```

Core AST → HIR 检查 span 为正。HIR → MIR 才建立完整占用网格并检测跨行合并冲突。

当前 v0.10 narrow slice 采用同一语义边界，但暂以 `InlineSequence` 作为 cell content。Surface string shorthand 归一化为 span 均为 1 的 cell；typed record 提供必需 `content` 和可选正整数 `row_span`/`column_span`。Core/HIR 不计算 continuation，也不保存 `gridSpan`/`vMerge`。

当前 v0.11 narrow slice 把 layout/width 从无类型 properties 中提升为 typed intent。`PreferredWidthIntent = Auto | Absolute(Length) | Percent(Rational)`；省略仍保留到 MIR，由 `NormalizeTables` 根据 column kinds 推导 fixed/autofit 和 table width。HIR 不把百分比换成页面 twips。

当前 v0.24 narrow slice 把 cell content 从 legacy 单个 `InlineSequence` 扩展为真正的 block vector，同时保持层间独立类型：

```text
core::TableCell { content: Vec<core::Block>, row_span, column_span, control, origin }
hir::TableCell  { content: Vec<hir::Block>,  row_span, column_span, control, origin }
mir::TableCell  { blocks:  Vec<mir::Block>,  grid_span, vertical_merge, control, origin }
```

Surface 的 `cell [inline]` 在 Core 边界归一化为一个 `ParagraphSyntaxOrigin::TableCell` paragraph；`cell { blocks }` 逐 block 走既有 story-aware lowering。header/row 的 `content_control` 包装对应 `w:tr`，cell control 包装 `w:tc`；动态 bool 属性在当前 `ExpansionId` 下先固化。table/row 的 `if`/`match`/`for`、局部 binding 和 grammar context 在这组 Core 类型出现之前已经消失。

旧参数 cell 与新 body cell 汇合到同一 `Table/TableRow/TableCell` 构造和 HIR lowering；因此 span、width、content control、field-update/image/MCE 深度扫描及所有后续 pass 不分动态/静态来源。header-only 是一行语义表格；无 header 且展开出零 row 的 table 在 MIR 前后端验证闭包中拒绝。

当前 v0.25 narrow slice 在 `Table/TableRow/TableCell` 上增加各自的 typed format，而不是一个跨层共享的 property bag。table format 包含 alignment/indent/direction/cell-spacing/default-margins/六边 borders/shading；row format 包含 exact/at-least height 与三态 allow-split；cell format 包含四边 margins、含 inside/diagonal 的 borders、shading、vertical alignment、六值 text direction、wrap 与 fit-text。border/shading/text-direction 复用 paragraph 的值域和校验逻辑，但 Core/HIR/MIR/LIR 的 table format 节点仍是独立类型。

Surface → Core 闭合非负绝对长度、枚举、非空 record、重复/未知字段和 bool 值域。legacy table 参数与 body table 共享 table format；row/cell format 只由 lossless `header/row/cell` body 表达。字体、字号、行距、段落对齐和 paragraph pagination 继续属于 cell `Vec<Block>` 内的 paragraph/run format，不在 cell properties 上复制。



### 5.8 Figure 与 Asset

```text
Figure {
    asset: HirAssetId,
    placement: FigurePlacementIntent,
    size: SizeIntent,
    crop: Optional<CropIntent>,
    alt_text: AltText,
    caption: Optional<HirFlowId>,
    symbol: Optional<HirSymbolId>,
    origin: OriginId,
}

FigurePlacementIntent =
    Inline
  | Float(FloatIntent)
```

```text
FloatIntent {
    horizontal: HorizontalAnchorIntent,
    vertical: VerticalAnchorIntent,
    wrap: WrapIntent,
    behind_text: bool,
    allow_overlap: bool,
}
```

HIR 表达相对页面、边距、栏或段落的意图，不表达 `wp:positionH`、`wp:wrapSquare` 等 QName。

当前 v0.17 还实例化了独立文本框内容流：

```text
HirTextbox {
    size: SizeIntent,
    offset: SignedPointIntent,
    horizontal_relative_to: Page | Margin | Column | Character,
    vertical_relative_to: Page | Margin | Paragraph | Line,
    wrap: None | Square | Tight | Through | TopAndBottom | Behind | InFront,
    body_margins: Optional<BoxMargins<Length>>,
    wrap_margins: BoxMargins<Length>,
    z_index: u32,
    allow_overlap: bool,
    locks: TextboxLocks,
    visible: bool,
    name: Optional<Text>,
    content: HirFlowId,
}
```

MIR 将 `HirFlowId` 注册为 `StoryKind::TextBox`，把长度合法化为有界 EMU，并固定 Word-compatible body inset defaults。LIR `WordTextbox` 保存 resolved `wp:anchor`/`wps:wsp` plan 与 nested `DocumentBlocks`；它不把 QName 泄漏回 HIR。nested textbox 在 Core 拒绝，textbox 内 image 与外层 drawing 共用 part-local ID/resource plan。

### 5.9 Math 与 Ruby

```text
MathBlock {
    expression: MathExpression,
    alignment: MathAlignment,
    origin: OriginId,
}

InlineMath {
    expression: MathExpression,
    origin: OriginId,
}

Ruby {
    base: HirInlineSequenceId,
    annotation: HirInlineSequenceId,
    alignment: RubyAlignment,
    size: Optional<Length>,
    raise: Optional<Length>,
    origin: OriginId,
}
```

`MathExpression` 应是项目自己的公式语义树。LaTeX、UnicodeMath 和 OMML 都是 adapter；HIR 不保存 OMML 节点。

## 6. HIR 定义平面

### 6.1 Cascade

样式属性必须区分继承、显式值和显式重置：

```text
Cascade<T> =
    Inherit
  | Value(T)
  | Reset

CascadeBool =
    Inherit
  | On
  | Off
```

`Reset` 表示明确取消继承效果；它与“没有设置”不同。

### 6.2 StyleCatalog

```text
StyleCatalog {
    paragraph: Arena<ParagraphStyleId, ParagraphStyle>,
    character: Arena<CharacterStyleId, CharacterStyle>,
    table: Arena<TableStyleId, TableStyle>,
    numbering: Arena<ListStyleId, ListStyle>,
    names: Map<StyleName, AnyStyleId>,
}
```

不同 style ID 类型阻止把字符样式错误应用到段落或表格。

```text
ParagraphStyle {
    name: StyleName,
    based_on: Optional<ParagraphStyleId>,
    next: Optional<ParagraphStyleId>,
    linked_character: Optional<CharacterStyleId>,
    properties: ParagraphProperties,
    run_properties: CharacterProperties,
    semantic_role: Optional<ParagraphRole>,
    origin: OriginId,
}
```

### 6.3 ThemeIntent

```text
ThemeIntent {
    colors: ThemeColorIntent,
    fonts: ThemeFontIntent,
    format: ThemeFormatIntent,
}
```

字体不是单一名称：

```text
FontIntent {
    ascii: FontSlotIntent,
    high_ansi: FontSlotIntent,
    east_asia: FontSlotIntent,
    complex_script: FontSlotIntent,
    hint: Optional<FontHint>,
}

FontSlotIntent =
    Explicit(FontFamilyName)
  | Theme(ThemeFontSlot)
  | Inherit
```

### 6.4 文档设置意图

```text
DocumentPolicyIntent {
    target_profile: TargetProfile,
    fallback: FallbackPolicy,
    locale: LanguageTag,
    update_fields_on_open: bool,
    track_revisions: bool,
    privacy: PrivacyPolicy,
    external_links: ExternalLinkPolicy,
    unchecked: UncheckedPolicy,
}
```

## 7. HIR 引用与注释平面

### 7.1 SymbolTable

```text
SymbolTable {
    symbols: Arena<HirSymbolId, Symbol>,
    by_name: Map<SymbolName, HirSymbolId>,
}

Symbol {
    kind: SymbolKind,
    target: SymbolTarget,
    display: Optional<TextValue>,
    origin: OriginId,
}

SymbolTarget =
    Block(HirBlockId)
  | Inline(HirInlineId)
  | Point(HirCursor)
```

Core AST → HIR 后不保留未解析的符号字符串。

当前 v0.14 的可执行 `SymbolCatalog` 先专门覆盖 bookmark：按声明顺序保存 `BookmarkSymbol`，以 `Map<String, HirBookmarkId>` 解析逻辑名；`Bookmark`、`Reference`、`PageReference` 只携带同一个 typed ID。Core 在 main/header/footer 共用声明表并延迟解析引用，因此前向和跨这些非 note story 的引用不会残留字符串；重复声明与未定义目标在生成任何 LIR 前诊断。

### 7.2 Cursor 与 Range

```text
HirCursor {
    sequence: HirInlineSequenceId,
    item: HirInlineId,
    offset: TextOffset,
    affinity: CursorAffinity,
}

CursorAffinity = Before | After

HirRange {
    start: HirCursor,
    end: HirCursor,
}
```

Cursor 必须落在同一 flow 最终可归属的 story 中。实际 story 在 MIR 才确定，因此 HIR 验证先检查共同 flow ancestry，MIR 验证再检查最终 story。

### 7.3 AnnotationCatalog

```text
AnnotationCatalog {
    bookmarks: Arena<HirBookmarkId, Bookmark>,
    comments: Arena<HirCommentId, Comment>,
    permissions: Arena<HirPermissionId, PermissionRange>,
    revisions: Arena<HirRevisionId, Revision>,
    custom_xml_ranges: Arena<HirCustomXmlRangeId, CustomXmlRange>,
}
```

```text
Bookmark {
    symbol: HirSymbolId,
    range: HirRange,
    column_range: Optional<ColumnRange>,
    origin: OriginId,
}

Comment {
    range: HirRange,
    body: HirFlowId,
    author: AuthorRef,
    parent: Optional<HirCommentId>,
    status: CommentStatus,
    created_at: Optional<Timestamp>,
    origin: OriginId,
}
```

完整模型最终使用上面的 `HirRange`。v0.14 的窄实现因语法已保证同一 inline sequence，暂以 `Bookmark { symbol, content }` wrapper 保存范围；这不是把 range 降格为 styled span，而是避免在 cursor 基础设施尚未完整开放时伪造跨段能力。footnote/endnote 可以引用全局符号，但禁止声明 bookmark。

v0.15 的窄 comment 实现暂以 `CommentRange { comment: CoreCommentId, anchor: InlineSequence }` 在 Core 表示语法已约束的同段 anchor，再在 HIR 以 typed `HirCommentId` 连接独立 body flow。完整 cursor 模型尚未开放，因此跨段/跨 story anchor 明确诊断，而不是把不支持的范围悄悄切成多个批注。

v0.16 的窄 revision 实现暂以 `RevisionRange { revision: HirRevisionId, content: InlineSequence }` 表达语法已约束的同段 content range，catalog entry 独立保存 `Insert|Delete`、author、可选 RFC 3339 date 与 origin。Core/HIR/MIR 使用不同 ID 域；MIR 将 range 正规化为 containing main story 中配对的 run-boundary events。field、bookmark、comment、note、nested revision 与其他 story 在进入 emitter 前诊断，因此此临时 wrapper 不冒充完整跨段 `HirRange`。

### 7.4 Revision

```text
Revision =
    InsertedContent(RevisionRange)
  | DeletedContent(RevisionRange)
  | MoveFrom(RevisionMoveEndpoint)
  | MoveTo(RevisionMoveEndpoint)
  | ParagraphPropertyChange(ParagraphPropertyRevision)
  | CharacterPropertyChange(CharacterPropertyRevision)
  | TablePropertyChange(TablePropertyRevision)
  | RowPropertyChange(RowPropertyRevision)
  | CellPropertyChange(CellPropertyRevision)
  | SectionPropertyChange(SectionPropertyRevision)
  | NumberingPropertyChange(NumberingPropertyRevision)
```

内容修订引用仍存在于 flow 中的内容范围；属性修订保存目标与旧属性快照。修订作者、时间和 session metadata 放在共同 `RevisionMetadata` 中。

## 8. HIR 资源与结构化数据平面

### 8.1 AssetCatalog

```text
AssetCatalog {
    assets: Arena<HirAssetId, Asset>,
    names: Map<AssetName, HirAssetId>,
}

Asset {
    source: AssetSource,
    media_type: Optional<MimeType>,
    sharing: SharingIntent,
    origin: OriginId,
}

AssetSource =
    Bytes(SharedBytes)
  | LocalPath(ValidatedPath)
  | ResolverKey(AssetResolverKey)

SharingIntent =
    ShareIfIdentical
  | KeepDistinct
  | SameEditableObject(SharedObjectKey)
```

网络 URL 不由 Asset 自动读取。外部数据访问必须经过显式 resolver 和 policy。

### 8.2 CustomDataCatalog

```text
CustomDataCatalog {
    stores: Arena<CustomDataStoreId, CustomDataStore>,
}

CustomDataStore {
    item_id: Guid,
    schema_refs: List<ExternalUri>,
    xml: ValidatedXmlPayload,
    origin: OriginId,
}
```

v0.18 在 Core/HIR/MIR/LIR 中只传播 typed `CustomDataStoreId`。LIR 才为每个 store 分配 `customXml/itemN.xml`、`customXml/itemPropsN.xml`、item-to-properties relationship、main-document relationship 和 content type；HIR/MIR 不保存 part path、QName 或 `rId`。

SDT binding 使用 `CustomDataStoreId + XPath + PrefixMapping`，不直接以字符串查找 OPC 部件。

### 8.3 ContentControl

```text
ContentControlProperties {
    id: ContentControlId,
    alias: Optional<TextValue>,
    tag: Optional<TextValue>,
    lock: Optional<ContentControlLock>,
    placeholder: Optional<PlaceholderRef>,
    temporary: Bool,
    appearance: Optional<ContentControlAppearance>,
    color: Optional<RgbColor>,
    binding: Optional<DataBindingIntent>,
    kind: ContentControlKind,
    origin: OriginId,
}

DataBindingIntent {
    store: CustomDataStoreId,
    xpath: XPathExpression,
    prefix_mappings: Optional<PrefixMappingText>,
}

ContentControlKind =
    RichText
  | PlainText { multiline }
  | ComboBox { items, last_value }
  | DropDownList { items, last_value }
  | Date { full_date, format, language }
  | Picture
  | Checkbox { checked, checked_state, unchecked_state }
  | Group
  | BuildingBlock { gallery, category }
  | Equation
  | Citation
  | Bibliography
  | RepeatingSection { title, allow_insert_delete }
  | RepeatingSectionItem
```

Content 是 placement 的一部分，不塞回 properties：`InlineContentControl` 持有 `InlineSequence`，`BlockContentControl` 持有 block flow，table row/cell 各自携带同型 control plan。四种 placement 共享同一属性校验、ID domain 和 Custom XML binding resolver；scope 不合法时在 Core 拒绝，LIR/emitter 不猜测或搬移内容。

v0.18 的 Word 2010 checkbox 与 Word 2012 appearance/color/repeating-section capability 在 MIR lowering 时固定，LIR 只携带 `w14`/`w15` vocabulary plan。story root 从嵌套 block、table、inline range 和 textbox 内容递归汇总 MCE namespace，避免无条件污染未使用扩展的文档。

v0.21 允许 `checked`、`multiline`、`temporary` 与 `allow_insert_delete` 从已解析参数、绑定、循环局部或 callable 参数/函数结果表达式取得 bool；Pure Frontend 通过当前 `ExpansionId` 在调用 ContentControl lowering 前固定每个实例的值。`ContentControlProperties` 与后续各层仍只保存 bool，不增加 expression union、loop/call node 或 evaluator handle。

## 9. MIR 总体结构

```text
mir::WordPlan {
    profile: ResolvedProfile,
    document: MainStoryPlan,
    stories: StoryArena,
    sections: SectionPlanList,
    styles: WordStyleCatalog,
    numbering: NumberingCatalog,
    theme: ThemePlan,
    settings: SettingsPlan,
    fonts: FontPlan,
    resources: ResourceCatalog,
    fields: FieldCatalog,
    notes: NotePlan,
    comments: CommentPlan,
    revisions: RevisionPlan,
    custom_data: CustomDataPlan,
    mail_merge: Optional<MailMergePlan>,
    compatibility: CompatibilityPlan,
    ids: IdDomainPlan,
    preserved: PreservedContentCatalog,
    capabilities: CapabilityManifest,
    origins: MirOriginMap,
}
```

MIR 是“一个 Word 文档需要哪些语义结构”的闭包，不是 OPC 包的闭包。

## 10. MIR Content Plane

### 10.1 StoryArena

```text
StoryArena {
    stories: Arena<StoryId, Story>,
    main: StoryId,
}

Story {
    kind: StoryKind,
    blocks: List<MirBlockId>,
    ranges: StoryRangeIndex,
    origin: OriginSet,
}
```

```text
StoryKind =
    Main
  | Header(HeaderSlot)
  | Footer(FooterSlot)
  | Footnotes
  | Endnotes
  | CommentBodies
  | TextBox(TextBoxOwnerId)
  | Glossary
```

当前 v0.12 可执行 `Story` 保存 `StoryKind`、typed block sequence 与 `SourceSpan`；`StoryArena` 保存唯一 main story。header/footer story kind 携带固定 `HeaderFooterSlot`，而 header/footer 类别由 kind variant 区分。`HeaderFooterReferences` 在每个 section 上保存六个 `Inherit | Owned(StoryId)` binding；正规化后才转换为有效引用。

当前 v0.13 为每个 note flow 注册一个独立 `StoryKind::Footnotes|Endnotes` story；`mir::NoteCatalog` 保存 `{ kind, story: StoryId, origin }`，正文 run 只保存 `NoteReference(MirNoteId)`。复数 story kind 表示目标 OOXML part 类别，不表示把所有 note body 预先拼成一个 story；MIR → LIR 才按 kind 汇集 entry 并分配 schema ID。

### 10.2 MIR Block

```text
mir::Block =
    Paragraph(ParagraphPlan)
  | Table(TablePlan)
  | ContentControl(BlockSdtPlan)
  | CustomXml(CustomXmlBlockPlan)
  | MathParagraph(MathParagraphPlan)
  | PreservedOpaque(OpaqueBlockId)
  | Unchecked(UncheckedBlockId)
```

MIR 中没有 `Heading`、`List`、`Figure` 这些高层节点：

- Heading 已变为带 outline/style plan 的 paragraph；
- List 已变为带 numbering reference 的 paragraph 序列；
- Figure 已变为 paragraph 中的 drawing atom 或显式 drawing paragraph；
- TOC 已变为 field plan；
- Section 已变为独立 `SectionPlanList`。

### 10.3 ParagraphPlan

```text
ParagraphPlan {
    id: MirParagraphId,
    style: Optional<MirParagraphStyleId>,
    properties: WordParagraphProperties,
    content: InlineTape,
    range_events: RangeEventList,
    section_end: Optional<MirSectionId>,
    origin: OriginSet,
}
```

当前 v0.17 MIR 把结构属性、直接格式和 style definition 共用的格式值分开：

```text
WordParagraphProperties {
    style: Optional<ParagraphStyleReference>,
    numbering: Optional<NumberingReference>,
    direct: WordParagraphFormat,
}

WordParagraphFormat {
    alignment: Optional<WordParagraphAlignment>,
    direction: Optional<WordParagraphDirection>,
    outline_level: Optional<WordOutlineLevel>,
    indentation: WordParagraphIndentation<Twips, HundredthCharacters>,
    spacing: WordParagraphSpacing<Twips, Multiple240>,
    pagination: WordParagraphPagination<Option<bool>>,
    typography: WordParagraphTypography<Option<bool>>,
    borders: WordParagraphBorders,
    shading: Optional<WordParagraphShading>,
    tabs: List<WordTabStop<Twips>>,
}
```

`Optional<bool>` 不可压成普通 `bool`：显式 `false` 必须生成 `w:val="0"`，才能覆盖 style 中的真值。`HundredthCharacters` 是 desugar 已验证的 `i32`，LIR 不再重新解释 decimal。LIR 保持相同 typed 结构；emitter 只做枚举名、属性值和 schema-order serialization。

### 10.4 InlineTape

```text
InlineTape {
    atoms: List<InlineAtom>,
}

InlineAtom =
    Text(TextAtom)
  | Tab(TabAtom)
  | Break(BreakAtom)
  | Symbol(SymbolAtom)
  | Hyperlink(HyperlinkAtom)
  | Field(FieldAtom)
  | Drawing(DrawingAtom)
  | Math(MathAtom)
  | Ruby(RubyAtom)
  | FootnoteReference(FootnoteRefAtom)
  | EndnoteReference(EndnoteRefAtom)
  | ContentControl(InlineSdtAtom)
  | PreservedOpaque(OpaqueInlineId)
  | Unchecked(UncheckedInlineId)
```

```text
TextAtom {
    text: TextValue,
    properties: WordRunProperties,
    origin: OriginSet,
}
```

当前可执行 MIR 使用等价的紧凑 `RunProperties`：`bold: bool`、`italic: bool`、`underline: bool`、`baseline: Optional<BaselinePosition>`、`strikethrough: bool`。这是现有 inline sugar 的直接格式闭环；样式定义仍保存完整 `UnderlineIntent` 与 `EmphasisMark` 枚举。MIR → LIR 不恢复定界符，只复制 typed properties；emitter 按 `w:rPr` schema 顺序写 `w:b`、`w:i`、`w:strike`、`w:u`、`w:vertAlign`。

相邻 TextAtom 只有在以下条件都相同时才允许合并：

- effective run properties；
- hyperlink 上下文；
- field 上下文；
- revision 上下文；
- content control 上下文；
- range event 边界；
- `xml:space` 派生结果。

### 10.5 RangeEvent

```text
RangeEvent {
    boundary: AtomBoundary,
    kind: RangeEventKind,
    id: MirRangeId,
    payload: RangePayload,
    origin: OriginSet,
}

RangeEventKind = Start | End | Point
```

`RangeScheduler` 在 MIR → LIR 时根据 range kind 和 schema context 生成确定顺序。不能依赖 HashMap 遍历顺序。

当前 v0.14 把 bookmark 精确落在这个 seam：`mir::Paragraph` 保存 `runs` 与独立的 `Vec<RangeEvent>`；事件 payload 是 `MirBookmarkId`，boundary 是 `0..=runs.len()` 的 run 间隙。lowering 在 start/end 前后关闭 run merge，确保边界不会因相同 properties 的文本合并而漂移；事件保持 source order，LIR emitter 按 boundary 在 runs 之间序列化 marker。

当前 v0.15 扩展同一 `Vec<RangeEvent>` payload，加入 typed `MirCommentId` 的 `CommentStart`/`CommentEnd`。同一 `InlineRunBuilder` 在 comment 两端调用 `push_atomic`，因此 marker 两侧均是 run-merge barrier；comment 与 bookmark event 保持 source order，MIR 不分配最终 `w:id`。

### 10.6 TablePlan

```text
TablePlan {
    id: MirTableId,
    layout: WordTableLayout,
    width: WordTableWidth,
    grid: TableGrid,
    format: WordTableFormat,
    header: Optional<TableRowPlan>,
    rows: List<TableRowPlan>,
    origin: OriginSet,
}

TableGrid {
    columns: List<WordTableWidth>,
    occupancy: Matrix<CellOccupancy>,
}

WordTableWidth =
    Auto
  | Twips(Twips)
  | Percent(PercentFiftieths)

CellOccupancy =
    Start(MirCellId)
  | HorizontalContinuation(MirCellId)
  | VerticalContinuation(MirCellId)
  | BothContinuation(MirCellId)
```

```text
TableRowPlan {
    cells: List<TableCellPlan>,
    format: WordTableRowFormat,
    control: Optional<WordContentControlProperties>,
    origin: OriginSet,
}

TableCellPlan {
    id: MirCellId,
    grid_start: usize,
    grid_span: NonZeroUsize,
    vertical_merge: VerticalMergePlan,
    preferred_width: Optional<WordTableWidth>,
    blocks: List<MirBlockId>,
    format: WordTableCellFormat,
    control: Optional<WordContentControlProperties>,
    origin: OriginSet,
}
```

MIR 验证确保每个单元格内容以 paragraph 结束。

当前 v0.25 MIR `NormalizeTables` 同时正规化占用、宽度和 table/row/cell 格式：`TableGrid` 保存 `Auto|Twips|PercentFiftieths` columns、row count 与扁平 row-major `CellOccupancy` matrix；每个语义 cell 获得 typed ID。table indent/cell-spacing/margins、row height 与 cell margins 在这里统一换成 twips。正规化后 `TableRow` 只保存需要实际生成的 Word cells，`TableCell` 保存可选同量纲合计 width、`NonZeroUsize grid_span`、`None|Restart|Continue`、typed format 与 block vector。Start cell 拥有原内容；vertical continuation 使用同一 source cell format 和终止空段落；horizontal/both continuation 只存在于 occupancy matrix，不生成额外 Word cell。

HIR → MIR 拒绝不可表示的 width、非法 fixed/auto-column 组合、span 越界、矩形与既有占用相交、cell 数过多和未完整覆盖的逻辑行。`row_count × column_count` 使用 checked multiplication，扁平 occupancy matrix 在分配前拒绝超过 1,000,000 slot；因此动态 table expansion 即使通过 50,000 节点前端预算，也不能触发无界网格分配。mixed-width span 的 preferred width 为 `None`，不跨量纲近似。MIR → LIR 不再次求解网格或格式：twips grid column 生成 `w:gridCol/@w:w`，auto/percent column 省略该属性；cell width 映射到可选 `w:tcW`。

LIR 只保留 schema-ready alignment/direction/text-direction/vertical-alignment enum、twips、border/shading 和 `Optional<bool>`。emitter 按 `CT_TblPr`、`CT_TrPr`、`CT_TcPr` 内容模型排序；header ownership 生成 `w:tblHeader`，`allow_split` 反向生成 `w:cantSplit`，`wrap` 反向生成 `w:noWrap`，explicit false 生成 `w:val="0"`。emitter 不修复表格。


### 10.7 SectionPlan

```text
SectionPlan {
    id: MirSectionId,
    story: StoryId,
    end_paragraph: MirParagraphId,
    break_to_next: SectionBreakKind,
    page: WordPagePlan,
    columns: WordColumnPlan,
    headers: HeaderReferencePlan,
    footers: FooterReferencePlan,
    page_numbering: WordPageNumberPlan,
    line_numbering: Optional<WordLineNumberPlan>,
    note_policy: WordNotePolicy,
    grid: Optional<WordDocumentGrid>,
    origin: OriginSet,
}
```

最后一个 section 在 MIR 中仍有显式计划；MIR → LIR 决定它进入 body 末尾而不是段落属性。

当前 v0.26 可执行路径保留上述 placement invariant，并把早期窄版 page/columns 正式收拢到 per-layer format：

```text
core::Section {
    blocks: Vec<Block>,
    regions: Vec<HeaderFooterRegion>,
    format: core::SectionFormat,
    explicit: bool,
    origin: SourceSpan,
}

hir::Section {
    content: HirFlowId,
    format: hir::SectionFormat,
    header_footer: HeaderFooterBinding,
    explicit: bool,
    origin: SourceSpan,
}

mir::SectionPropertiesPlan {
    page: Optional<WordPagePlan>,
    columns: Optional<WordColumnPlan>,
    line_numbering: Optional<WordLineNumberingPlan>,
    break_kind: SectionBreakKind,
}
```

Core 与 HIR 分别拥有独立的 `SectionFormat/PageSetup/PageSize/PageMargins/ColumnLayout` 类型；Core 保存已验证的 rational `Length` 和语义枚举，HIR 只逐字段重建，不共享节点类型。`PageIntent::ConsumerDefault` 使隐式 section 不生成 page properties；explicit section 即使省略 `page`/`columns` 也仍拥有合法 section boundary。

HIR → MIR 是唯一 Word 单位正规化点：A3/A4/A5/Letter/Legal/Tabloid 映射到 canonical portrait twips，显式 landscape preset 交换宽高，自定义纸型保留作者给出的宽高；orientation、四边 margin、header/footer distance、gutter、mirror-margins 和 equal-column count/spacing/separator 被固化为 `WordPagePlan`/`WordColumnPlan`。MIR 值已满足 `1..=31680` page dimension、`1..=45` column count 和 checked twips 表示约束。

MIR → LIR 不再次求解版式，只构造 schema-ready `PageProperties { PageSize, PageMargins, mirror_margins }` 与 `SectionColumns { count, spacing, separator }`。LIR 非末节把同一 `SectionProperties` 附到边界 paragraph，末节单独保存在 `WordDocument` body 末尾；emitter 按 `CT_SectPr` 次序写 `w:pgSz`、`w:pgMar`、`w:mirrorMargins`、`w:lnNumType`、`w:cols`。当前没有逐栏宽度、分页引擎或 emitter fallback。

当前 v0.12 将上述 section 子集扩展为：

```text
mir::Section {
    story: StoryId,
    block_count: usize,
    properties: Optional<SectionPropertiesPlan>,
    header_footer: HeaderFooterReferences,
    origin: SourceSpan,
}
```

`block_count` 使多个逻辑 section 可以切分同一个 main story，而不复制正文 blocks。HIR → MIR 把每个 owned region flow 转为 `Owned(StoryId)`，未声明槽位继续保留 `Inherit`。MIR → LIR 只为本地 `Owned` 槽位写 section reference；省略槽位由 Word 按上一节同槽继承。lowering 同时按 section 顺序跟踪有效 first 槽位以推导 `title_page`，并由任一本地 even 槽位推导 document-level `even_and_odd_headers`。当前语法不能显式清除已继承槽位。

当前 v0.17 在 `SectionPropertiesPlan` 中加入独立的 `WordLineNumberingPlan { count_by, start, restart, distance }`。Core/HIR 保留 section 参数的 typed integer/enum/`auto|Length` 意图；MIR 把显式或默认值合法化为 `count_by: 1..=100`、`start: 0..=32767`、`Continuous|Page|Section` 和可选 twips distance；LIR 仅在启用时按 `CT_SectPr` 次序写 `w:lnNumType/@w:countBy|start|restart|distance`。paragraph 的 `include|suppress` 仍是独立 tri-state `w:suppressLineNumbers`，不启动 section 行号。

## 11. MIR Definition Plane

### 11.1 WordStyleCatalog

```text
WordStyleCatalog {
    paragraph: Arena<MirParagraphStyleId, WordParagraphStyle>,
    character: Arena<MirCharacterStyleId, WordCharacterStyle>,
    table: Arena<MirTableStyleId, WordTableStyle>,
    numbering: Arena<MirNumberingStyleId, WordNumberingStyle>,
    latent: LatentStylePlan,
    defaults: WordDocumentDefaults,
}
```

每个 style 同时保存：

- 语义来源；
- 分配后的 Word style key；
- based-on/next/link handle；
- 原始属性图；
- 可选 effective properties cache；
- 是否为内置样式；
- locale-sensitive built-in name。

当前 v0.17 formatting slice 将 definition plane 扩展为可执行的 paragraph/character 双 catalog：

- Surface 接受单例 `theme`、`style <name>: paragraph|character` 与 inline `span(style?: ..., font?: ..., color?: ...)`；span 至少需要一个格式参数。Core 用按 kind 分离的 name maps 解析 `ParagraphStyleId`/`CharacterStyleId`，并把 `font`/`color` 保存为独立 direct `CharacterStyleProperties`；同名跨 kind 合法，错误 kind/未知 reference 在 lowering 前诊断。
- `ParagraphStyleProperties` 由 `font + color + ParagraphFormat` 组成，与 direct paragraph 调用同一个格式 lowering；character style 由 `font + color` 组成，并固定 based-on `DefaultParagraphFont`。custom inheritance、`next`/`link`、table/numbering style 与 effective cache 仍未实现。
- `FontFamilyPlan` 保存 `ascii/high_ansi/east_asia/complex_script` 四个可选 literal/theme intent；`FontProperties` 另保存 half-point size、bold/italic/underline/baseline/emphasis、scale、signed spacing/position、kerning、underline color/highlight，以及 caps/smallCaps/strike/dstrike/outline/shadow/emboss/imprint/vanish。每个 scalar 都在 Core 使用窄类型完成值域和精确可表示性验证。
- HIR/MIR/LIR 各有独立 style ID/catalog。MIR run 的 optional `character_style` 与 direct properties 并存；span 两端建立 merge barrier，嵌套 optional style 与 direct properties 分别按“最内层显式值”覆盖。LIR emitter 在 `CT_RPr` 首位写可选 `w:rStyle`，其余 direct 属性按 rFonts → effects → color/spacing/scale/kern/position/size/highlight/underline/baseline/emphasis 次序写出；Word 级联中 direct properties 覆盖 named style。
- LIR package 仅在需要时建立 theme/styles part、content type 和 main-document relationship。`DefaultParagraphFont` 与 custom `DslCharacter<N>`、custom `DslParagraph<N>` ID 都按声明序确定，不依赖 Word 本地化名称。


### 11.2 NumberingCatalog

```text
NumberingCatalog {
    abstract_defs: Arena<NumberingDefId, AbstractNumberingPlan>,
    instances: Arena<NumberingInstanceId, NumberingInstancePlan>,
    pictures: Arena<NumberingPictureId, NumberingPicturePlan>,
}

AbstractNumberingPlan {
    levels: FixedList<NumberingLevelPlan, 9>,
    multi_level_type: MultiLevelType,
    style_link: Optional<MirParagraphStyleId>,
    numbering_style_link: Optional<MirNumberingStyleId>,
}
```

不足九级的列表使用未启用 level slot，而不是可变且无边界的层级编号。

### 11.3 ThemePlan 与 FontPlan

```text
ThemePlan {
    color_scheme: ThemeColorScheme,
    font_scheme: ThemeFontScheme,
    format_scheme: ThemeFormatScheme,
    color_mapping: WordColorMapping,
}

FontPlan {
    fonts: Arena<FontId, FontRecord>,
    embedding: FontEmbeddingPlan,
    substitutions: FontSubstitutionPolicy,
}
```

MIR 保留主题槽和字体四槽，不将字体选择压缩成一个字符串。

### 11.4 SettingsPlan

```text
SettingsPlan {
    view: ViewSettings,
    zoom: Optional<ZoomSettings>,
    update_fields: bool,
    track_revisions: bool,
    even_and_odd_headers: bool,
    compatibility: CompatibilityPlan,
    protection: Optional<DocumentProtectionPlan>,
    variables: DocumentVariableMap,
    locale: LanguageTag,
    privacy: PrivacySettingsPlan,
}
```

### 11.5 NotePlan

```text
NoteCatalog {
    notes: List<NotePlan>,
}

NotePlan {
    kind: Footnote | Endnote,
    story: StoryId,
    origin: OriginSet,
}

RunContent::NoteReference(MirNoteId)
```

当前 v0.13 保留单一 source-order `MirNoteId` 供正文引用，避免高层提前接触 OOXML 整数。MIR → LIR 验证每个 note story 恰好消费一次，再按 `kind` 分成两个 ID domain；脚注和尾注分别从 1 开始编号。正文 reference 与 part entry 必须来自同一个 mapping，禁止 emitter 二次分配。

### 11.6 CompatibilityPlan


compat settings 由规范定义为开放键值集合，因此允许专门的 typed bag：

```text
CompatibilityPlan {
    known: KnownCompatibilityFlags,
    open: List<CompatibilitySetting>,
}

CompatibilitySetting {
    name: CompatName,
    uri: NamespaceUri,
    value: CompatValue,
    origin: OriginSet,
}
```

该开放 bag 只用于 `compatSetting`，不能扩散到普通属性模型。

## 12. MIR Reference、Range 与 ID Plane

### 12.1 Typed handle

```text
BookmarkHandle(u32)
CommentHandle(u32)
RevisionHandle(u32)
DrawingHandle(u32)
FootnoteHandle(u32)
EndnoteHandle(u32)
FieldHandle(u32)
ContentControlHandle(u32)
```

### 12.2 ID domain

```text
IdDomainPlan {
    bookmarks: IdDomain<BookmarkHandle>,
    comments: IdDomain<CommentHandle>,
    revisions: IdDomain<RevisionHandle>,
    drawings: IdDomain<DrawingHandle>,
    content_controls: IdDomain<ContentControlHandle>,
    paragraphs: IdDomain<MirParagraphId>,
}
```

每个 domain 定义：

- 唯一性作用域；
- 合法 lexical type；
- 保留值；
- imported ID 复用策略；
- generated ID 分配顺序；
- profile 需要的扩展 ID，例如 paraId、textId、durableId。

当前 v0.13 的可执行路径在 MIR 使用统一 `MirNoteId` 追踪 source identity，在 LIR 才建立互相独立的 `WordNoteKind::Footnote|Endnote` 整数域。每个存在的域保留 `-1` 给 separator、`0` 给 continuation separator，普通生成项按 source order 使用 `1..`；同一个数值可合法地同时出现在 footnote 与 endnote 域。

### 12.3 FieldCatalog

```text
FieldCatalog {
    fields: Arena<FieldHandle, WordFieldPlan>,
}

WordFieldPlan {
    kind: FieldKind,
    instruction: FieldInstruction,
    cached_result: Optional<InlineTape>,
    dirty: bool,
    locked: bool,
    representation: FieldRepresentation,
    origin: OriginSet,
}

FieldRepresentation = Simple | Complex
```

MIR 可以生成 instruction，但不执行 instruction。
当前 v0.4 narrow slice 不开放 raw instruction constructor。HIR 只携带 `PageNumber`、`PageCount` 和 typed `TableOfContents` intent；MIR 才把它们合法化为 `FieldInstruction` 与 `FieldRepresentation`。PAGE/NUMPAGES 选择 `Simple`，TOC 选择 `Complex`；三者都显式设为 dirty、unlocked，且 `cached_result` 保持 `None`，不以常量文本伪造页面或目录结果。

MIR → LIR 后，dirty field 使 PackagePlan 按需生成 `word/settings.xml`、settings relationship 与 content type，并持久化 `w:updateFields=true`。这只是 consumer 更新请求：编译器不实现分页、TOC 构建或域执行。不含 dirty field 的 package 不生成 settings part。

当前 v0.14 把 `Reference(MirBookmarkId)` 与 `PageReference(MirBookmarkId)` 加入同一 `FieldInstruction` 枚举；LIR 从 bookmark mapping 生成 ` REF DslBookmarkN \h ` / ` PAGEREF DslBookmarkN \h `，固定 Simple、dirty、unlocked、无 cached result。`WordBookmark` 同时拥有生成的 `w:id` 和 lexical name，marker 与 field 共用这一对象，禁止 emitter 各自二次分配。书签本身不增加 OPC part、relationship 或 content type；只有 dirty field 继续触发现有 settings 规则。


### 12.4 CommentPlan

```text
CommentPlan {
    comments: Arena<CommentHandle, WordCommentPlan>,
    authors: AuthorCatalog,
    mode: CommentMode,
}

CommentMode =
    Legacy
  | Modern
```

Modern 模式包含 thread、person、durable ID、comment extensibility 和 reaction 的 capability decision，但尚未出现 commentsExtended 部件路径。

当前 v0.15 只实例化 `Legacy` 分支：`CommentPlan` 按声明顺序保存 typed `WordCommentId`、author、可选 initials 与 comment-body story；LIR 从该唯一映射分配 `w:id = 0..`。anchor 事件、紧随 end marker 的 reference、`comments.xml` entry 和 comment-body image relationship 都引用同一 handle。`Modern` 分支仍是设计目标，不生成占位部件或伪 durable ID。

### 12.5 RevisionPlan

```text
RevisionPlan {
    revisions: Arena<RevisionHandle, WordRevisionPlan>,
    authors: AuthorCatalog,
    sessions: RevisionSessionCatalog,
}
```

内容修订在 InlineTape 和 block sequence 上形成 wrapper plan；属性修订附着到相应 property plan，并保存 previous property snapshot。

当前 v0.16 只实例化内容修订的 `Insert`/`Delete` 分支：`RevisionCatalog` 按源码顺序保存 typed `MirRevisionId`、kind、author、可选 date；paragraph lowering 生成配对的 `RevisionStart`/`RevisionEnd` run-boundary events，并把两端都设为 run-merge barrier。LIR 从 catalog 唯一分配 `w:id = 0..`，insert wrapper 内使用普通 `w:t`，delete wrapper 内使用 `w:delText`。该 plan 不隐式请求 `w:trackRevisions`，也不伪造 move、property-change、rsid 或 session metadata。

## 13. MIR Resource Plane

```text
ResourceCatalog {
    images: Arena<ImageResourceId, ImageResourcePlan>,
    media: Arena<MediaResourceId, MediaResourcePlan>,
    fonts: Arena<EmbeddedFontId, EmbeddedFontPlan>,
    packages: Arena<EmbeddedPackageId, EmbeddedPackagePlan>,
    ole: Arena<OleResourceId, OleResourcePlan>,
    active_x: Arena<ActiveXResourceId, ActiveXResourcePlan>,
    charts: Arena<ChartResourceId, ChartPlan>,
    diagrams: Arena<DiagramResourceId, DiagramPlan>,
}
```

### 13.1 共享策略

```text
ResourceSharing =
    ContentAddressed
  | Distinct
  | SharedEditableObject(ObjectIdentity)
  | PreservedImported(ImportedPartId)
```

图片通常使用 `ContentAddressed`。OLE、ActiveX、嵌入包默认使用 `Distinct`，避免在 Word 中编辑一处时意外改变多个引用。

当前 v0.3 narrow slice 已把该规则落实为：

- HIR `AssetCatalog` 只保存 opaque source key 与 provenance，`Figure` 只持有 typed handle；
- HIR → MIR 时通过 `AssetStore` 一次性读取每个 source key，检测 PNG/JPEG 签名，并按 `(format, digest, bytes)` 内容寻址；摘要碰撞仍以字节比较判定；
- MIR `DrawingParagraph` 保存 `ImageResourceId`、显式 `EmuSize` 与 `AlternativeText`，不保存部件名或 `rId`；
- LIR 才分配 media part、image relationship、局部 relationship ID 与 DrawingML 节点；Emitter 只序列化已验证计划；
- `Inline` 已实现；`Anchor` 及 crop/rotation/effects/caption/外部链接仍是显式 unsupported capability。

### 13.2 DrawingPlan

```text
DrawingPlan {
    resource: DrawingResourceRef,
    extent: EmuSize,
    placement: DrawingPlacement,
    geometry: Optional<ShapeGeometryPlan>,
    text_box: Optional<StoryId>,
    alt_text: AltText,
    origin: OriginSet,
}

DrawingPlacement =
    Inline(InlineDrawingPlan)
  | Anchor(AnchorDrawingPlan)
```

MIR 选择 DrawingML、WordprocessingShape、Chart、Diagram 或 preserved VML 承载；该选择写入 capability manifest。

## 14. LIR 总体结构

LIR 把 OOXML 分成两个正交模型：

```text
Package Model     OPC 部件、关系、内容类型、签名状态
Vocabulary Model  XML 命名空间、QName、内容模型、属性和值
```

两者不能混成一个 XML 树。XSD 不描述全部 OPC 部件关系，OPC 关系也不描述 XML 内容模型。

```text
lir::PackagePlan {
    profile: VocabularyProfile,
    parts: PartGraph,
    relationships: RelationshipGraph,
    content_types: ContentTypeMap,
    namespaces: NamespaceRegistry,
    schema: SchemaCatalogRef,
    part_constraints: PartConstraintCatalogRef,
    conformance: ConformanceState,
    origins: LirOriginMap,
}
```

## 15. OPC Package Model

### 15.1 PartGraph

```text
PartGraph {
    parts: Arena<PartHandle, Part>,
    root_relationships: RelationshipSetId,
}

Part {
    kind: PartKind,
    name: AllocatedPartName,
    content_type: ContentType,
    body: PartBody,
    relationships: RelationshipSetId,
    multiplicity_key: Optional<PartInstanceKey>,
    origin: OriginSet,
}
```

```text
PartBody =
    Xml(XmlDocumentId)
  | Binary(SharedBytes)
  | PreservedOpaque(OpaquePartId)
  | Unchecked(UncheckedPartId)
```

### 15.2 PartKind

`PartKind` 表达语义类别，不以 content type 字符串作为类别：

```text
PartKind =
    MainDocument
  | Styles
  | Settings
  | Numbering
  | Theme
  | FontTable
  | WebSettings
  | Header
  | Footer
  | Footnotes
  | Endnotes
  | Comments
  | CommentsExtended
  | CommentsIds
  | CommentsExtensible
  | People
  | Image
  | Media
  | Chart
  | ChartStyle
  | ChartColorStyle
  | DiagramData
  | DiagramLayout
  | DiagramStyle
  | DiagramColors
  | DiagramDrawing
  | CustomXmlItem
  | CustomXmlProperties
  | MailMergeRecipients
  | EmbeddedPackage
  | OleObject
  | ActiveXBinary
  | ActiveXXml
  | VbaProject
  | VbaData
  | PrinterSettings
  | CoreProperties
  | ExtendedProperties
  | CustomProperties
  | Thumbnail
  | GlossaryDocument
  | SignatureOrigin
  | Signature
  | Unchecked
```

`PartKind` 不等于 XSD root element。一个 part spec 同时定义内容类型、根元素、默认路径族、允许的关系和 multiplicity。

### 15.3 PartSpec

```text
PartSpec {
    kind: PartKind,
    root: Optional<SchemaElementId>,
    content_type: ProfiledContentType,
    default_path: PartPathPattern,
    multiplicity: PartMultiplicity,
    allowed_sources: PartKindSet,
    allowed_outgoing: RelationshipKindSet,
    binary: bool,
}
```

`PartSpec` 来源于 ECMA-376 Part 1 的部件约束、Part 2 OPC 规则和 Microsoft 扩展规范。它不能只从 XSD 自动推导。

### 15.4 RelationshipGraph

```text
RelationshipGraph {
    sets: Arena<RelationshipSetId, RelationshipSet>,
    relationships: Arena<RelationshipHandle, Relationship>,
}

Relationship {
    source: RelationshipSource,
    kind: RelationshipKind,
    target: RelationshipTarget,
    origin: OriginSet,
}

RelationshipSource =
    PackageRoot
  | Part(PartHandle)

RelationshipTarget =
    Internal(PartHandle)
  | External(ExternalUri)
```

同一个目标部件可由不同 source 引用。relationship kind 的合法性由 source part spec 检查，不能作为全局边类型处理。

当前 v0.12 的可执行 package plan 已为 header/footer 落实该约束：`PartKind::Header|Footer` 对应 typed `PartBody::Header|Footer`，main document 以 `RelationshipKind::Header|Footer` 指向 region part；region 中图片以 `RelationshipSource::Part(region_part)` 指向共享 image part。relationship ID 只在各 source 的局部集合中分配，因此 `document.xml.rels` 与 `headerN.xml.rels` 可以合法复用 `rId1`，emitter 不以全局 ID 猜测 source。

当前 v0.13 对 note part 使用相同的 source-local 原则：main document 以 typed `Footnotes|Endnotes` relationship 指向相应 part；note story 中的图片从 `footnotes.xml` 或 `endnotes.xml` 自己的 `.rels` 指向 media part。只有实际存在对应 kind 时才创建 part、relationship 与 content-type override。

### 15.5 RelationshipKind

```text
RelationshipKind =
    OfficeDocument
  | Styles
  | Settings
  | Numbering
  | Theme
  | FontTable
  | Header
  | Footer
  | Footnotes
  | Endnotes
  | Comments
  | CommentsExtended
  | CommentsIds
  | CommentsExtensible
  | People
  | Image
  | Media
  | Hyperlink
  | Chart
  | DiagramData
  | DiagramLayout
  | DiagramQuickStyle
  | DiagramColors
  | DiagramDrawing
  | CustomXml
  | CustomXmlProperties
  | Package
  | OleObject
  | Control
  | VbaProject
  | VbaData
  | AttachedTemplate
  | GlossaryDocument
  | MailMergeRecipients
  | PrinterSettings
  | Font
  | CoreProperties
  | ExtendedProperties
  | CustomProperties
  | SignatureOrigin
  | Signature
  | Unchecked
```

profile registry 把该 enum 映射到 Strict、Transitional 或 Microsoft 扩展 URI。

### 15.6 ContentTypeMap

```text
ContentTypeMap {
    defaults: Map<FileExtension, ContentType>,
    overrides: Map<PartName, ContentType>,
}
```

生成策略：

1. 收集全部 part 的 content type；
2. 同一扩展名只有一个稳定类型时可使用 Default；
3. 同扩展名出现多个类型时使用 Override；
4. 禁止同一 part 命中冲突声明；
5. preserved imported part 可保留原声明，但必须重新验证全局无歧义。

## 16. OOXML Vocabulary Model

### 16.1 SchemaCatalog

```text
SchemaCatalog {
    profile: VocabularyProfile,
    namespaces: NamespaceTable,
    elements: ElementDefinitionTable,
    attributes: AttributeDefinitionTable,
    complex_types: ComplexTypeTable,
    simple_types: SimpleTypeTable,
    groups: ModelGroupTable,
    attribute_groups: AttributeGroupTable,
    content_models: ContentModelTable,
}
```

SchemaCatalog 在构建项目时由官方 XSD 生成紧凑只读数据，不在每次生成文档时解析 XSD。

### 16.2 Profile bundle

```text
VocabularyProfile =
    StrictCore
  | WordTransitional
  | Word365Ext
```

各 profile 的 schema bundle：

| Profile | 内容词表 | OPC 词表 |
|---|---|---|
| StrictCore | ECMA-376 Strict 子集 | 固定 OPC 2006 命名空间 |
| WordTransitional | ECMA-376 Transitional Word 相关闭包 | 固定 OPC 2006 命名空间 |
| Word365Ext | Transitional + MS-DOCX + MS-ODRAWXML 扩展闭包 | 固定 OPC 2006 命名空间 |

Strict/Transitional 切换内容 QName 和 officeDocument relationship URI，不切换 OPC content-types、relationships、core-properties 和 digital-signature 命名空间。

### 16.3 Namespace 与 QName

```text
NamespaceId(u16)
LocalNameId(u32)

QName {
    namespace: NamespaceId,
    local: LocalNameId,
}
```

QName 不保存 prefix。prefix 只是序列化选择：

```text
PrefixPlan {
    preferred: Map<NamespaceId, Prefix>,
    imported: Map<OpaqueId, NamespaceSnapshot>,
}
```

Emitter 为已知命名空间使用稳定前缀，例如 `w`、`r`、`a`、`wp`、`m`、`mc`。Opaque subtree 保存自己的 namespace snapshot。

### 16.4 ElementDefinition

```text
ElementDefinition {
    qname: QNameId,
    type_id: SchemaTypeId,
    global: bool,
    nillable: bool,
    abstract_element: bool,
    substitution_head: Optional<SchemaElementId>,
}
```

### 16.5 ComplexType 与内容模型

```text
ComplexTypeDefinition {
    base: Optional<SchemaTypeId>,
    derivation: TypeDerivation,
    content_model: ContentModelId,
    attributes: AttributeUseSetId,
    mixed: bool,
}

ContentParticle =
    Element(ElementParticle)
  | Sequence(ParticleList)
  | Choice(ParticleList)
  | All(ParticleList)
  | GroupRef(ModelGroupId)
  | Any(WildcardParticle)
  | Empty
```

每个 particle 带 `minOccurs` 和 `maxOccurs`。

构建时 schema generator 将复杂 particle 编译为紧凑 validation automaton：

```text
ContentAutomaton {
    start: StateId,
    transitions: TransitionTable,
    accepting: BitSet<StateId>,
}
```

安全 XML builder 追加 child 时推进 automaton state，从而立即发现顺序、choice 和 occurrence 错误。最终 `finish_element` 检查 accepting state。

### 16.6 Attribute use

```text
AttributeUse {
    attribute: SchemaAttributeId,
    required: bool,
    default: Optional<SchemaValue>,
    fixed: Optional<SchemaValue>,
}
```

attributeGroup、attribute ref 和 complex type inheritance 在 schema generator 中展开为只读 `AttributeUseSet`。保留来源 metadata 供调试，但运行时不重复遍历 XSD 继承图。

### 16.7 SimpleType

```text
SimpleTypeDefinition =
    Builtin(BuiltinSimpleType)
  | Restriction(RestrictionType)
  | Enumeration(EnumType)
  | List(ListType)
  | Union(UnionType)
```

restriction 至少覆盖：

- min/max inclusive/exclusive；
- length/minLength/maxLength；
- pattern；
- whiteSpace；
- enumeration；
- base64Binary 与 hexBinary；
- QName；
- date/time；
- token 和 language。

### 16.8 XML Document

```text
XmlDocument {
    root: LirNodeId,
    nodes: XmlArena,
    declaration: XmlDeclaration,
    origin: OriginSet,
}

XmlNode {
    element: ElementName,
    attributes: AttributeList,
    children: ChildList,
    validation: NodeValidationState,
    origin: OriginSet,
}

ElementName =
    Known(SchemaElementId)
  | Extension(QNameId)
  | Unchecked(QNameId)
```

```text
XmlChild =
    Element(LirNodeId)
  | Text(XmlText)
  | PreservedOpaque(OpaqueXmlId)
  | Unchecked(UncheckedXmlId)
```

已知 children 保持 schema 顺序。XML attributes 语义上无序，但 Emitter 使用稳定顺序；round-trip opaque start tag 保留原 lexical form。

### 16.9 Attribute value

```text
XmlAttribute {
    name: AttributeName,
    value: XmlValue,
    origin: OriginSet,
}

AttributeName =
    Known(SchemaAttributeId)
  | Extension(QNameId)
  | Unchecked(QNameId)
```

```text
XmlValue =
    Schema(SchemaValue)
  | Relationship(RelationshipHandle)
  | PartReference(PartHandle)
  | ScopedId(AllocatedScopedId)
  | UncheckedLexical(TextValue)
```

relationship、part 和 ID 引用保留为 typed hole，Emitter 最后转换成 lexical string。

## 17. 三层 OOXML 抽象接口

LIR 内部提供三层接口，而不是只提供 generic XML：

```text
Semantic Part Facade
        ↓
Schema-Typed Node Builder
        ↓
Unchecked Raw Builder
```

### 17.1 Semantic Part Facade

MIR lowering 只调用语义 facade：

```text
MainDocumentBuilder
StylesPartBuilder
NumberingPartBuilder
SettingsPartBuilder
ThemePartBuilder
HeaderFooterBuilder
NotesPartBuilder
CommentsPartBuilder
DrawingBuilder
ChartPartBuilder
CustomXmlPartBuilder
```

例如 `StylesPartBuilder` 接收 `WordStyleCatalog`，内部负责：

- 创建 styles part；
- 选择根 QName；
- 按 schema 顺序生成 docDefaults、latentStyles 和 style；
- 建立主文档到 styles 的 relationship；
- 注册 content type；
- 处理 Strict/Transitional namespace。

调用者不传入 `/word/styles.xml`、content type URI、relationship type URI 或 `w:styles` 字符串。

### 17.2 Schema-Typed Node Builder

Expert Typed 层可以直接使用 schema ID：

```text
TypedElementBuilder {
    schema: SchemaCatalogRef,
    element: SchemaElementId,
    state: ContentState,
    attributes: AttributeList,
    children: ChildList,
}
```

它允许表达官方 schema 中存在但尚未进入 Semantic Part Facade 的长尾元素，同时继续验证内容模型、属性和类型。

### 17.3 Unchecked Raw Builder

仅用于：

- 新版 Microsoft 扩展尚未进入 schema bundle；
- 私有 vendor namespace；
- 必须原样嵌入的已知外部片段；
- 用户明确接受合规风险的实验。

Unchecked builder 仍必须通过 PackageBuilder 注册 namespace、part、relationship 和 content type。

## 18. OOXML 集中注册表

所有 URI 和 profile 差异必须集中，禁止散落字符串常量。

```text
OoxmlRegistry {
    vocabularies: SchemaCatalogSet,
    namespaces: NamespaceRegistry,
    parts: PartConstraintCatalog,
    relationships: RelationshipTypeRegistry,
    content_types: ContentTypeRegistry,
    roots: PartRootRegistry,
}
```

### 18.1 Semantic key

上层 facade 使用稳定 semantic key：

```text
SemanticElementKey =
    Document
  | Body
  | Paragraph
  | ParagraphProperties
  | Run
  | RunProperties
  | Text
  | Table
  | TableRow
  | TableCell
  | SectionProperties
  | Drawing
  | FieldBegin
  | FieldSeparator
  | FieldEnd
```

registry 按 profile 映射到 QName。Semantic key 只覆盖 facade 需要的核心元素；完整长尾通过 SchemaElementId 访问。

### 18.2 关系与内容类型

```text
ProfiledRelationshipType {
    strict: Optional<RelationshipTypeUri>,
    transitional: Optional<RelationshipTypeUri>,
    extension: Optional<RelationshipTypeUri>,
}

ProfiledContentType {
    docx: Optional<ContentType>,
    docm: Optional<ContentType>,
    dotx: Optional<ContentType>,
    dotm: Optional<ContentType>,
}
```

OPC registry 与内容 vocabulary profile 分离，避免把 Strict namespace 错误应用到 `.rels` 和 `[Content_Types].xml`。

## 19. Markup Compatibility 抽象

### 19.1 MIR 只做 capability decision

MIR 不直接构造 `mc:AlternateContent` 或 `mc:Ignorable`。MIR 只记录：

```text
CapabilityDecision {
    requested: Capability,
    selected: Representation,
    fallback: Optional<Representation>,
    required_namespaces: NamespaceSet,
    fidelity: Fidelity,
    origin: OriginSet,
}
```

### 19.2 LIR 生成 MC

```text
McPlan {
    ignorable: NamespaceSet,
    process_content: QNameSet,
    preserve_elements: QNameSet,
    preserve_attributes: QNameSet,
}
```

LIR 根据实际使用的扩展 QName 计算根节点的 `mc:Ignorable`。未实际使用的扩展命名空间不应被写入。

需要 Choice/Fallback 时使用 typed 结构：

```text
AlternateContentPlan {
    choices: List<ChoicePlan>,
    fallback: Optional<FallbackPlan>,
}

ChoicePlan {
    requires: NamespaceSet,
    content: List<XmlChild>,
}
```

新生成内容只有在 capability plan 明确要求时才写 AlternateContent；导入的未知 AlternateContent 默认 opaque 保存。

## 20. Opaque 与 lexical fidelity

### 20.1 Opaque XML

```text
OpaqueXml {
    raw: SharedBytes,
    namespace_snapshot: NamespaceSnapshot,
    parent_context: QNameId,
    anchor: OpaqueAnchor,
    digest: ContentDigest,
    origin: ImportedNodeId,
}
```

`NamespaceSnapshot` 保存片段入口处的有效 prefix→namespace 绑定。重新嵌入时：

1. 检查父上下文仍兼容；
2. 保留片段内已有 namespace declaration；
3. 对依赖祖先但片段内未声明的 prefix 补齐等价声明；
4. 不改变片段内部 prefix、属性顺序和空白；
5. 验证 digest，确保未发生意外修改。

### 20.2 OpaqueAnchor

```text
OpaqueAnchor =
    BeforeKnownChild(ImportedNodeId)
  | AfterKnownChild(ImportedNodeId)
  | AtSchemaSlot(SchemaSlotId, Ordinal)
  | ReplaceImportedSubtree(ImportedNodeId)
```

如果用户删除 anchor 对应的已知节点，round-trip policy 必须决定：

- 连同 opaque 内容删除；
- 移动到相邻 schema slot；
- 拒绝修改并报告冲突。

默认策略是拒绝不明确的重定位。

### 20.3 Opaque attribute

已知元素上的未知属性需要单独保存 lexical token：

```text
OpaqueAttribute {
    raw_name: QualifiedNameToken,
    raw_value: AttributeLexicalValue,
    namespace_snapshot: NamespaceSnapshot,
    ordinal: usize,
}
```

编辑已知属性时不得重写未知属性。

## 21. Unchecked 抽象

```text
UncheckedRequest {
    site: UncheckedSite,
    reason: TextValue,
    required_profile: Optional<TargetProfile>,
    origin: OriginId,
}

UncheckedSite =
    Element(UncheckedXmlFragment)
  | Attribute(UncheckedAttribute)
  | Part(UncheckedPart)
  | Relationship(UncheckedRelationship)
```

raw XML 不能直接硬编码 relationship ID、part path 或共享 ID。它使用 typed hole：

```text
RawHole =
    Relationship(RelationshipHandle)
  | Part(PartHandle)
  | ScopedId(ScopedIdHandle)
  | NamespacePrefix(NamespaceId)
```

Emitter 在确定最终 lexical value 后填充 hole。

Unchecked 可绕过 schema membership 和内容模型，但不能绕过：

- XML well-formedness；
- Part URI 合法性；
- ZIP 安全；
- relationship 闭包；
- content type 存在性；
- namespace 正确绑定；
- 显式 emit acknowledgement。

## 22. HIR → MIR lowering

建议使用固定 pass 顺序，不建立公共 pass trait：

```text
1. ValidateHir
2. ResolveStyles
3. ResolveSymbols
4. ExpandLists
5. NormalizeTables
6. AssignFlowsToStories
7. NormalizeInlineContent
8. NormalizeRanges
9. PlanFields
10. PlanSections
11. PlanResources
12. SelectCapabilities
13. AllocateMirHandles
14. ValidateMir
```

### 22.1 ResolveStyles

输入：StyleCatalog、直接属性、主题意图。  
输出：WordStyleCatalog、effective property cache、稳定 style key。  
错误：继承环、style kind 不匹配、内置样式冲突。

### 22.2 ResolveSymbols

输入：SymbolTable、CrossReference、Bookmark。  
输出：typed symbol target、合法 Word bookmark name plan。  
错误：未定义、重复定义、不允许的跨 story 引用。

### 22.3 ExpandLists

输入：嵌套 ListBlock。  
输出：paragraph sequence、NumberingCatalog、level reference。  
错误：超过九级、非法 start、空列表策略冲突。

### 22.4 NormalizeTables

输入：语义 layout、table/column preferred width、row/column span，以及 typed table/row/cell format。  
输出：WordTableWidth plan、TableGrid、CellOccupancy、vertical merge plan、schema-ready twips/enum/border/shading/explicit-bool format。  
错误：不可表示的量纲、非法 width/layout 组合、越界、交叉占用、非矩形合并、列数不一致。

当前 v0.25 已实现 auto/absolute/percent preferred width、fixed/autofit、合并网格、rich block cell 与 table/row/cell direct properties；该 pass 只做 Word 单位、occupancy/width 与 continuation-format 正规化，不做 page layout 或 named table-style cascade。

### 22.5 AssignFlowsToStories

输入：section body、region、note、comment body、text box flow。  
输出：StoryArena、section story slice 与 typed region story binding。  
错误：section 出现在非正文 flow、range 跨 story、region kind/slot 不匹配、owned flow 没有唯一 owner。

当前 v0.15 已实现 section body、header/footer region、footnote/endnote flow 与 comment body flow：main flow 降为唯一 main story，每个 owned region、note flow 与 comment body flow 降为独立 typed story。comment body 由对应 typed comment handle 唯一拥有，field-update 和 image-resource 聚合覆盖该 story；text box flow 尚未开放。

### 22.6 NormalizeInlineContent

输入：嵌套 span、hyperlink、field、content control。  
输出：InlineTape 和 structural context。  
错误：非法 wrapper 交叉、hyperlink 嵌套、field 结构冲突。

### 22.7 NormalizeRanges

输入：bookmark/comment/permission/revision/custom XML ranges。  
输出：range event、统一 atom boundary、ID handle。  
错误：跨 story、失效 cursor、不允许的空范围、修订配对错误。

### 22.8 SelectCapabilities

输入：目标 profile、fallback policy、所有 feature request。  
输出：Representation、CapabilityManifest。  
错误：Deny 策略下需要有损 fallback、没有可用表示。

## 23. MIR → LIR lowering

固定顺序：

```text
1. CreatePackageRoot
2. AllocateCoreParts
3. LowerDefinitions
4. LowerMainStory
5. LowerHeadersAndFooters
6. LowerNotes
7. LowerCommentsAndRevisions
8. LowerResources
9. LowerCustomData
10. LowerSettingsAndProperties
11. ResolvePartRelationships
12. ComputeMarkupCompatibility
13. AllocateLexicalIds
14. BuildContentTypes
15. ValidatePackageAndXml
```

### 23.1 AllocateCoreParts

根据实际 MIR 内容按需创建：

- main document；
- styles；
- settings；
- numbering；
- theme；
- font table；
- core/app/custom properties。

空 numbering、comments、notes 和 media 部件不生成。

### 23.2 LowerDefinitions

定义先 lowering，以便正文引用 style、numbering、theme 和 font handle。MIR 中仍使用 handle；LIR 统一分配 lexical ID。

### 23.3 LowerMainStory

负责：

- body；
- paragraph/run；
- table；
- field；
- section properties 的特殊放置；
- relationship hole；
- range marker；
- revision wrapper；
- content control 和 custom XML wrapper。

### 23.4 LowerResources

每个 ResourcePlan 生成一个或多个 part：

- image → media part；
- chart → chart part、workbook/style/color part；
- SmartArt → data/layout/style/colors/drawing part set；
- OLE → embedding part 与可选 preview image；
- ActiveX → binary/XML part pair；
- embedded font → font part 和 font table reference。

资源 lowering 返回 `PartSetHandle`，而不是假定一个资源只有一个 part。

### 23.5 ComputeMarkupCompatibility

扫描实际 LIR known extension nodes 和 typed extension nodes，计算 namespace usage 和 MC 属性。Opaque subtree 自己的 namespace/MC lexical form保持原样。

## 24. 身份、分配与确定性

### 24.1 三类身份

```text
Semantic Identity   HIR symbol、style、asset、node
Planning Identity   MIR story、resource、comment、field、numbering
Serialization Identity LIR part、relationship、XML ID、part path
```

它们不能相互替代。

### 24.2 分配器

```text
PartNameAllocator
RelationshipIdAllocator
ScopedIdAllocator<Domain>
BookmarkNameAllocator
StyleKeyAllocator
MediaNameAllocator
```

分配器输入稳定 handle，输出 lexical ID。默认确定性策略：

1. imported 可复用合法且无冲突的原 ID；
2. generated 按稳定 traversal 和 domain 顺序分配；
3. 冲突时只重分配 generated；
4. 必须重分配 imported 时产生 round-trip warning；
5. 不依赖 HashMap 遍历顺序；
6. 需要 GUID 的扩展使用注入的 `IdSeed`，支持确定性模式和随机模式。

### 24.3 内容寻址

图片等不可变资源可以按以下 key 去重：

```text
ResourceKey {
    digest: ContentDigest,
    media_type: MimeType,
    semantic_variant: ResourceVariant,
}
```

不能只按文件名去重，也不能默认对可编辑 OLE 对象做内容寻址。

## 25. 功能到 OOXML 的整合矩阵

| 功能 | HIR | MIR | LIR Part | 主要 OOXML 抽象 |
|---|---|---|---|---|
| 正文 | Section/Flow/Paragraph | Main Story/ParagraphPlan | MainDocument | Document/Body/Paragraph/Run/Text |
| 标题 | ParagraphRole::Heading | outline paragraph + style | MainDocument + Styles | paragraph style、outline level |
| 样式 | StyleCatalog | WordStyleCatalog | Styles | docDefaults、latentStyles、style graph |
| 主题 | ThemeIntent | ThemePlan | Theme | color/font/format scheme |
| 字体 | FontIntent | FontPlan | FontTable + optional font parts | four-slot font mapping、font relationship |
| 列表 | ListBlock | NumberingCatalog + paragraphs | Numbering + MainDocument | abstract numbering、instance、level ref |
| 表格 | semantic spans + typed table/row/cell format | TableGrid/CellOccupancy + schema-ready format | MainDocument | table/grid/row/cell/span/merge + tblPr/trPr/tcPr |
| Section | top-level Section + typed SectionFormat/PageIntent/ColumnLayout | SectionPlan + WordPagePlan/WordColumnPlan | MainDocument + header/footer | section properties、page size/margins/orientation、mirror margins、equal columns、references |
| 页眉页脚 | RegionCatalog | Header/Footer Story | Header/Footer | hdr/ftr root、relationship |
| 图片 | Asset/Figure | ImageResource + DrawingPlan | Media + source story part | drawing、inline/anchor、image rel |
| 浮动对象 | FloatIntent | AnchorDrawingPlan | source story part | position、wrap、extent、doc properties |
| 域 | FieldIntent | WordFieldPlan | containing story part | simple/complex field、cached result |
| 目录 | Toc Intent | TOC field plan | MainDocument + Settings | field instruction、update fields |
| 脚注尾注 | NoteReference/NoteCatalog | Note Story/NotePlan | Footnotes/Endnotes | note ID、separator、reference |
| 书签与引用 | Symbol/Bookmark/Ref | BookmarkHandle/FieldPlan | containing story part | start/end marker、REF/PAGEREF |
| 批注 | Comment range/thread | CommentPlan | Comments + extension parts | comment marker、comment body、modern IDs |
| 修订 | RevisionCatalog | RevisionPlan | containing story + settings | insertion/deletion/move/property change |
| 内容控件 | ContentControl | SdtPlan | containing story + optional CustomXml | SDT properties/content/data binding |
| Custom XML | CustomDataStore | CustomDataPlan | CustomXmlItem/Properties | datastore item、item props、relationship |
| 公式 | MathExpression | MathPlan | containing story | OMML facade |
| 图表 | Chart Intent/Asset | ChartPlan | Chart part set | chart facade、workbook relationships |
| SmartArt | Diagram Intent/Asset | DiagramPlan | Diagram part set | data/layout/style/colors/drawing |
| 超链接 | Hyperlink | HyperlinkAtom | source story relationship set | external/internal relationship hole |
| 文档属性 | Metadata | PropertyPlan | Core/Extended/Custom Properties | OPC core + Office properties vocabularies |
| 设置与保护 | DocumentPolicyIntent | SettingsPlan | Settings | typed settings/protection/compatibility |
| 未知 XML | Unchecked request | unchecked plan | owning XML part | unchecked fragment + namespace + holes |
| 未知二进制 | opaque/unchecked asset | preserved resource | explicit part | bytes + content type + relationship |

当前 v0.13 的可执行整合补全了该行：Surface/Core/HIR 的 typed note handle 与独立 flow 经 MIR note story 转为 LIR `WordNotes`；每种 part 自动含 separator `-1`、continuation separator `0`，普通 entry 从 1 起；emitter 在 main story 与 note body 首段生成配对 reference，并把 note-body field 纳入 `updateFields` 聚合。

当前 v0.14 的书签/引用整合补全了对应矩阵行：Surface 双中括号 range 与全命名 field 经 Core 全局符号解析、HIR typed ID、MIR run-boundary event，最终成为 containing story 中配对的 `w:bookmarkStart`/`w:bookmarkEnd` 和 `REF`/`PAGEREF` simple field。`w:id` 从 0、lexical name 从 `DslBookmark1` 按声明顺序稳定分配；逻辑源码名不会出现在 OOXML。bookmark 不创建新 part 或 relationship。

当前 v0.15 的 legacy comment 整合补全了批注矩阵的基础子集：Surface 双中括号 comment range 经 Core `CommentCatalog`、HIR body flow、MIR comments story 与 shared run-boundary events，最终生成 main story 中配对的 `w:commentRangeStart/End`、紧随 end 的 `w:commentReference`，以及 `word/comments.xml` 中同 ID 的 `w:comment` body。ID 从 0 按声明顺序稳定分配；package 仅在存在 comment 时增加 comments part、content type、main relationship 和 body-local relationships。reply/thread、modern extension parts 和跨段 anchor 未开放。

## 26. Rust 模块细化

```text
src/
├── ir/
│   ├── mod.rs
│   ├── id.rs
│   ├── origin.rs
│   ├── text.rs
│   ├── unit.rs
│   ├── hir/
│   │   ├── document.rs
│   │   ├── flow.rs
│   │   ├── block.rs
│   │   ├── inline.rs
│   │   ├── style.rs
│   │   ├── range.rs
│   │   ├── annotation.rs
│   │   ├── asset.rs
│   │   └── data.rs
│   ├── mir/
│   │   ├── document.rs
│   │   ├── story.rs
│   │   ├── paragraph.rs
│   │   ├── table.rs
│   │   ├── section.rs
│   │   ├── style.rs
│   │   ├── numbering.rs
│   │   ├── range.rs
│   │   ├── field.rs
│   │   ├── annotation.rs
│   │   ├── resource.rs
│   │   └── capability.rs
│   └── lir/
│       ├── package.rs
│       ├── part.rs
│       ├── relationship.rs
│       ├── content_type.rs
│       ├── namespace.rs
│       ├── xml.rs
│       ├── value.rs
│       ├── opaque.rs
│       └── unchecked.rs
├── ooxml/
│   ├── registry.rs
│   ├── profile.rs
│   ├── schema.rs
│   ├── part_constraints.rs
│   ├── facade/
│   │   ├── document.rs
│   │   ├── styles.rs
│   │   ├── numbering.rs
│   │   ├── settings.rs
│   │   ├── notes.rs
│   │   ├── comments.rs
│   │   ├── drawing.rs
│   │   ├── chart.rs
│   │   └── custom_xml.rs
│   ├── typed/
│   │   ├── builder.rs
│   │   ├── content_model.rs
│   │   └── simple_type.rs
│   └── unchecked/
│       ├── fragment.rs
│       └── part.rs
├── lower/
│   ├── hir_to_mir/
│   └── mir_to_lir/
├── emit/
├── import/
└── diagnostic/
```

Schema generator 是开发工具，不放在运行时主路径：

```text
tools/schema-gen/
├── xsd_reader.rs
├── type_resolver.rs
├── content_automaton.rs
├── part_registry.rs
└── codegen.rs
```

## 27. 验证闭包

### 27.1 HIR 闭包

一个合法 HIR 必须满足：

- 至少一个 section；
- 所有 flow、block、inline、style、symbol、asset 和 data store 引用存在；
- section 不嵌套；
- style kind 匹配且无继承环；
- cursor 落在有效文本边界；
- range 起止顺序合法；
- 表格 span 为正；
- note/comment body flow 存在；
- 不出现 QName、part path、relationship ID 和 OOXML lexical value。

### 27.2 MIR 闭包

一个合法 MIR 必须满足：

- 所有 HIR feature 已得到 capability decision；
- 所有 flow 已归属到 story 或结构容器；
- range 不跨 story；
- list 已转换为 paragraph + numbering；
- table grid 无冲突且 occupancy slot 数不超过 1,000,000；
- section end paragraph 已确定；
- field representation 已确定；
- resource sharing 已确定；
- typed unit 无溢出；
- ID domain 无冲突；
- 不出现 QName、part path 和最终 relationship ID。

### 27.3 LIR 闭包

一个合法 validated LIR 必须满足：

- PartGraph 中 part name 唯一；
- package root 只有一个 officeDocument 主关系；
- internal relationship 目标存在；
- external relationship 明确标记 External；
- relationship kind 对 source part 合法；
- content type map 无歧义；
- XML root 与 PartSpec 匹配；
- known XML 节点通过内容模型；
- known attribute 通过 simple type；
- Strict/Transitional 内容词表不混用；
- OPC 词表保持固定命名空间；
- Microsoft 扩展具有正确 MC 处理；
- relationship/part/ID hole 全部可解析；
- validated 状态中不存在 unchecked site。

### 27.4 Unchecked 闭包

unchecked LIR 仍必须满足：

- XML well-formed；
- namespace 正确绑定；
- part name 合法且唯一；
- ZIP entry 安全；
- relationship 闭合；
- content type 存在；
- unchecked site 和 reason 可追踪；
- emit policy 明确允许 unchecked。

## 28. 设计结论

具体 IR 固定为：

```text
HIR = DocumentIntent
    = semantic sections + flows + definitions + symbols + ranges + assets + policies

MIR = WordPlan
    = stories + normalized paragraphs/tables + Word definitions + typed handles
      + resource plans + capability decisions

LIR = PackagePlan
    = PartGraph + RelationshipGraph + ContentTypeMap
      + Schema-Typed XML + Opaque/Unchecked payload
```

OOXML 抽象固定为三层：

```text
Semantic Part Facade
    面向 MIR lowering，隐藏部件、关系、QName 和 schema 顺序

Schema-Typed Node Builder
    面向完整官方词表和专家能力，保持 XSD 验证

Unchecked Raw Builder
    面向未知扩展，保持 OPC/XML 基础完整性并传播合规风险
```

最重要的约束是：

1. HIR/MIR 不能演变成带少量辅助函数的 XML DOM；
2. LIR 不能只是一组字符串和 HashMap；
3. XSD vocabulary 与 OPC part constraints 必须分别建模；
4. profile 差异和 URI 必须集中在 registry；
5. range、resource、definition 和 provenance 必须是一等平面；
6. 所有跨层引用使用 typed handle 和显式 lowering map；
7. create 与 round-trip 共用 LIR/OPC 基础设施，但不共用虚构的反向 HIR 恢复流程；
8. callable catalog、调用图、求值栈和 `ExpansionId` 必须在 typed Core 前完全消失，不得伪装成 HIR/MIR 内容节点。
