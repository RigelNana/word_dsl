# Word DSL 具体 IR 与 OOXML 抽象设计

> 状态：具体数据模型基线  
> 上层架构：[Word DSL / IR 分层架构设计](./dsl-ir-architecture.md)  
> 格式研究：[Word 与 OOXML 研究文档](./word-ooxml-research.md)
> 语言基线：[Word DSL 语言设计](./dsl-language-design.md)  
> Rust 规范：[Rust 编码规范](./rust-coding-guidelines.md)

## 1. 本文解决的问题

上层架构已经确定：

```text
DSL Source -> Lossless CST -> Surface AST -> Core AST -> HIR -> MIR -> LIR -> DOCX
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
    page: PageIntent,
    columns: ColumnIntent,
    header_footer: HeaderFooterBinding,
    page_numbering: PageNumberIntent,
    line_numbering: Optional<LineNumberIntent>,
    footnote_policy: NotePolicy,
    endnote_policy: NotePolicy,
    grid: Optional<DocumentGridIntent>,
    break_to_next: SectionBreakKind,
    title_page: bool,
    origin: OriginId,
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
    indentation: ParagraphIndentation,
    spacing: ParagraphSpacing,
    keep_with_next: CascadeBool,
    keep_together: CascadeBool,
    widow_control: CascadeBool,
    page_break_before: CascadeBool,
    tabs: List<TabStop>,
}

ParagraphIndentation {
    start: Optional<Length>,
    end: Optional<Length>,
    first_line: Optional<Length>,
    hanging: Optional<Length>,
}

ParagraphSpacing {
    before: Optional<Length>,
    after: Optional<Length>,
    line: Optional<Multiple(PositiveDecimal) | Exact(Length) | AtLeast(Length)>,
}

TabStop {
    position: Length,
    alignment: TabAlignment,
    leader: TabLeader,
}
```

当前 v0.9 narrow slice 已按该边界贯通显式 `paragraph(...)` 的直接段落格式。Core/HIR 保留 `Length`、logical tab alignment、line-spacing rule 和三态布尔级联意图；HIR → MIR 才确定性换算 twips 与每行 240 单位的 multiple spacing；MIR/LIR 的 `WordParagraphFormat` 可直接映射 `w:pPr`。`first_line`/`hanging` 互斥，tab position 在 Surface validation 后按物理 twips 排序且去重。heading 的内建 keep intent 也使用同一 format 类型，不再另建平行 `KeepIntent`。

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
    id: HirTableId,
    style: Optional<TableStyleRef>,
    direct: TableProperties,
    layout: Optional<TableLayoutIntent>,
    width: Optional<PreferredWidthIntent>,
    columns: List<PreferredWidthIntent>,
    rows: List<TableRow>,
    caption: Optional<TextValue>,
    description: Optional<TextValue>,
    origin: OriginId,
}

TableRow {
    cells: List<TableCell>,
    repeat_as_header: bool,
    allow_split: CascadeBool,
    height: Optional<RowHeightIntent>,
    origin: OriginId,
}

TableCell {
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    content: HirFlowId,
    properties: CellProperties,
    origin: OriginId,
}
```

Core AST → HIR 检查 span 为正。HIR → MIR 才建立完整占用网格并检测跨行合并冲突。

当前 v0.10 narrow slice 采用同一语义边界，但暂以 `InlineSequence` 作为 cell content。Surface string shorthand 归一化为 span 均为 1 的 cell；typed record 提供必需 `content` 和可选正整数 `row_span`/`column_span`。Core/HIR 不计算 continuation，也不保存 `gridSpan`/`vMerge`。

当前 v0.11 narrow slice 把 layout/width 从无类型 properties 中提升为 typed intent。`PreferredWidthIntent = Auto | Absolute(Length) | Percent(Rational)`；省略仍保留到 MIR，由 `NormalizeTables` 根据 column kinds 推导 fixed/autofit 和 table width。HIR 不把百分比换成页面 twips。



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
    xml: StructuredXmlData,
    properties: CustomDataProperties,
    origin: OriginId,
}
```

SDT binding 使用 `CustomDataStoreId + XPath + PrefixMapping`，不直接以字符串查找 OPC 部件。

### 8.3 ContentControl

```text
ContentControlProperties {
    alias: Optional<TextValue>,
    tag: Optional<TextValue>,
    lock: ContentControlLock,
    appearance: Optional<ContentControlAppearance>,
    placeholder: Optional<PlaceholderRef>,
    binding: Optional<DataBindingIntent>,
    kind: ContentControlKind,
}

ContentControlKind =
    RichText
  | PlainText
  | Checkbox
  | ComboBox
  | DropDown
  | Date
  | Picture
  | RepeatingSection
  | RepeatingSectionItem
  | Bibliography
  | Citation
  | Equation
```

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

当前 v0.9 MIR 把结构属性与直接格式分开：

```text
WordParagraphProperties {
    style: Optional<ParagraphStyleReference>,
    outline_level: Optional<WordOutlineLevel>,
    numbering: Optional<NumberingReference>,
    direct: WordParagraphFormat,
}

WordParagraphFormat {
    alignment: Optional<WordParagraphAlignment>,
    indentation: WordParagraphIndentation<Twips>,
    spacing: WordParagraphSpacing<Twips, Multiple240>,
    keep_with_next: Optional<bool>,
    keep_together: Optional<bool>,
    widow_control: Optional<bool>,
    page_break_before: Optional<bool>,
    tabs: List<WordTabStop<Twips>>,
}
```

`Optional<bool>` 不可压成普通 `bool`：显式 `false` 必须生成 `w:val="0"`，才能覆盖 style 中的真值。LIR 保持相同 typed 结构；emitter 只做枚举名与 schema-order serialization，不再解释 DSL 长度、倍率或级联语义。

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

### 10.6 TablePlan

```text
TablePlan {
    id: MirTableId,
    style: Optional<MirTableStyleId>,
    properties: WordTableProperties,
    layout: WordTableLayout,
    width: WordTableWidth,
    grid: TableGrid,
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
TableCellPlan {
    id: MirCellId,
    grid_start: usize,
    grid_span: NonZeroUsize,
    vertical_merge: VerticalMergePlan,
    preferred_width: Optional<WordTableWidth>,
    content: List<MirBlockId>,
    properties: WordCellProperties,
    origin: OriginSet,
}
```

MIR 验证确保每个单元格内容以 paragraph 结束。

当前 v0.11 MIR `NormalizeTables` 同时正规化占用与宽度：`TableGrid` 保存 `Auto|Twips|PercentFiftieths` columns、row count 与扁平 row-major `CellOccupancy` matrix；每个语义 cell 获得 typed ID。正规化后 `TableRow` 只保存需要实际生成的 Word cells，`TableCell` 保存可选同量纲合计 width、`NonZeroUsize grid_span`、`None|Restart|Continue` 和必需 paragraph。Start cell 拥有原内容；vertical continuation 使用终止空段落；horizontal/both continuation 只存在于 occupancy matrix，不生成额外 Word cell。

本切片在 HIR → MIR 拒绝不可表示的 width、非法 fixed/auto-column 组合、span 越界、矩形与既有占用相交、cell 数过多和未完整覆盖的逻辑行。mixed-width span 的 preferred width 为 `None`，不跨量纲近似。MIR → LIR 不再次求解网格：twips grid column 生成 `w:gridCol/@w:w`，auto/percent column 省略该属性；cell width 映射到可选 `w:tcW`。emitter 不修复表格。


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

当前 v0.7 narrow slice 保留上述 placement invariant，但只实现其可执行子集：Core `Section` 持有 `PageSetup`/`ColumnCount` 与 scoped block；HIR 把 A4 和统一 margin 展开为四边 semantic `Length`；MIR `SectionPropertiesPlan` 固化 Word page twips、必需的 header/footer/gutter 距离、等宽栏数和 `NextPage`；LIR 非末节把 section properties 附到边界 paragraph，末节单独保存在 `WordDocument` body 末尾。隐式 consumer-default section 不生成 `w:sectPr`，因此不改变旧的最小包。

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

当前 v0.8 narrow slice 先实现上述 definition plane 的可执行最小闭环：

- Surface 接受顶层单例 `theme` 与具名 `style <name>: paragraph` 声明；Core 以固定 property schema 校验值，并把 `styles.<name>` 解析成 `ParagraphStyleId`，不把样式名作为普通字符串向后传递。
- Core/HIR 保留 literal font/color 与 `theme.fonts.major|minor`、`theme.primary` 的区别；MIR `WordStyleCatalog` 同时持有 built-in heading 需求、可选 theme 与按声明序排列的 paragraph style。
- MIR → LIR 把长度转换为 twips、字号转换为 half-points，并为自定义样式分配稳定 `WordParagraphStyleId`；正文 paragraph 只携带 built-in/custom typed style reference。
- LIR package 仅在需要时建立 theme/styles part、content type 和 main-document relationship；emitter 把 theme intent 映射到 DrawingML slots，把样式属性按 `w:style` 的 `w:pPr`/`w:rPr` schema 顺序写出。
- 本切片的 `based_on` 固定为 Normal；custom inheritance graph、`next`/`link` handle、effective-properties cache、character/table/numbering style arena 仍属于后续能力，不能由本切片的简化结构推断为已实现。
- paragraph style 的 `font` property 已覆盖 literal/theme font family、正 half-point size、bold/italic、18 个 `ST_Underline` 值、baseline/strikethrough 与 5 个 `ST_Em` 值。LIR emitter 将它们分别写为 `w:rFonts`、`w:sz`/`w:szCs`、`w:b`/`w:i`、`w:u`、`w:vertAlign`、`w:strike` 与 `w:em`，并遵守 `CT_RPr` 子元素顺序。
- inline `__text__`、`^text^`、`~text~`、`~~text~~` 分别降级为 single underline、superscript、subscript 和 single strikethrough 的直接 run properties；它们可与 `**bold**`、`*italic*` 嵌套组合。当前没有把这些 direct properties 提升成持久化 character style。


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

### 11.5 CompatibilityPlan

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

### 12.5 RevisionPlan

```text
RevisionPlan {
    revisions: Arena<RevisionHandle, WordRevisionPlan>,
    authors: AuthorCatalog,
    sessions: RevisionSessionCatalog,
}
```

内容修订在 InlineTape 和 block sequence 上形成 wrapper plan；属性修订附着到相应 property plan，并保存 previous property snapshot。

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

输入：语义 layout、table/column preferred width 与 row/column span。
输出：WordTableWidth plan、TableGrid、CellOccupancy、vertical merge plan。
错误：不可表示的量纲、非法 width/layout 组合、越界、交叉占用、非矩形合并、列数不一致。

当前 v0.11 已实现 auto/absolute/percent preferred width、fixed/autofit、合并网格与 string content 子集；嵌套 flow、row/cell properties 仍留在该 pass 的后续扩展中。

### 22.5 AssignFlowsToStories

输入：section body、region、note、comment body、text box flow。  
输出：StoryArena 与 flow→story map。  
错误：section 出现在非正文 flow、range 跨 story。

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
| 表格 | semantic spans | TableGrid/CellOccupancy | MainDocument | table/grid/row/cell/span/merge |
| Section | top-level Section | SectionPlan | MainDocument + header/footer | section properties、references |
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
- table grid 无冲突；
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
7. create 与 round-trip 共用 LIR/OPC 基础设施，但不共用虚构的反向 HIR 恢复流程。
