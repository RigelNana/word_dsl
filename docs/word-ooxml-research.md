# Word 与 OOXML 研究文档（v1.0）

> 面向「高层 DSL → 语义 IR → 布局/Word IR → OPC/OOXML Emit」架构的第一份中文研究基线。
> 本轮只研究 **Word 桌面应用功能** 与 **OOXML 生态（ECMA-376 / ISO 29500 / Microsoft Open Specifications）**；
> **不**设计 DSL 语法/语义、Rust API 或任何实现代码。
> 文档写作日期：2026-08-24。全部关键结论逐节给出可点击一手来源；无法穷尽之处明确界定并给出可复现的清单方法。

---

## 目录

1. [研究范围、现实基线与版本基线](#1-研究范围现实基线与版本基线)
2. [规范地图：一手来源与可访问性](#2-规范地图一手来源与可访问性)
3. [Word 完整功能矩阵](#3-word-完整功能矩阵)
4. [OPC：包、部件、关系、内容类型、签名](#4-opc包部件关系内容类型签名)
5. [WordprocessingML 主体](#5-wordprocessingml-主体)
6. [绘图：DrawingML / VML / 图表 / SmartArt / 公式](#6-绘图drawingml--vml--图表--smartart--公式)
7. [Markup Compatibility 与 Microsoft 扩展命名空间](#7-markup-compatibility-与-microsoft-扩展命名空间)
8. [Strict 与 Transitional](#8-strict-与-transitional)
9. [国际化：复杂脚本、双向文字、CJK、字体](#9-国际化复杂脚本双向文字cjk字体)
10. [安全、隐私、数字签名](#10-安全隐私数字签名)
11. [边界与长尾清单](#11-边界与长尾清单)
12. [「完整标签/属性」边界：可审计闭包](#12-完整标签属性边界可审计闭包)
13. [面向多层 IR 的约束与建议](#13-面向多层-ir-的约束与建议)
14. [术语表](#14-术语表)
15. [参考资料（只收一手来源）](#15-参考资料只收一手来源)
- [附录 A：Word 相关 XSD 文件表与统计](#附录-aword-相关-xsd-文件表与统计)
- [附录 B：Word 相关命名空间全量元素名索引](#附录-bword-相关命名空间全量元素名索引)
- [附录 C：Word 相关命名空间全量属性名索引](#附录-cword-相关命名空间全量属性名索引)
- [附录 D：MS-DOCX 扩展 schema 闭包统计](#附录-dms-docx-扩展-schema-闭包统计)
- [附录 E：Word 包部件与内容类型速查表](#附录-eword-包部件与内容类型速查表)

---

## 1. 研究范围、现实基线与版本基线

### 1.1 现实基线

本研究的“Word”以 **Microsoft 365 桌面版 Word（Windows）** 为现实基线（当前主版本 Word 16.x，即 Office 2016 至今的同一版本线；写作时 MS-DOCX 规范修订为 **23.0，2026-08-18** 发布）。凡是“Word 的行为”，指 Word 在 Windows 上的实际读写行为，与任何 OOXML 标准规定分开陈述（见 1.3）。

研究边界：

- **范围**：Word 能表达的用户功能 → OOXML 如何承载（包部件、命名空间、关键元素）→ 生成器视角的难点与保真风险。
- **非目标**：DSL 语法/语义设计、Rust API 设计、实现代码、性能方案。
- **产出**：`docs/word-ooxml-research.md`（本文档），为下一轮「多层 IR 设计」提供事实依据。

### 1.2 规范版本基线

| 规范 | 版本 | 备注 | 来源（可点击） |
|---|---|---|---|
| ECMA-376 第 1 部分 *Fundamentals And Markup Language Reference* | 5th edition，2016-12 | 含 **Strict** 词表与全部 XSD/RELAX NG schema；WordprocessingML、DrawingML、Math 等主词表；也是 ISO/IEC 29500-1:2016 的内容 | [ECMA-376 页面](https://ecma-international.org/publications-and-standards/standards/ecma-376/) · [Part 1 zip](https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip) |
| ECMA-376 第 2 部分 *Open Packaging Conventions* | 5th edition，**2021-12** | OPC：包、部件、关系、内容类型、数字签名；是标准家族中最新修订的部分 | [Part 2 zip](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip) |
| ECMA-376 第 3 部分 *Markup Compatibility and Extensibility* | 5th edition，2015-12 | MC 词汇：`AlternateContent`/`Choice`/`Fallback` 与 `Ignorable`/`ProcessContent`/`MustUnderstand`/`Requires` | [Part 3 zip](https://ecma-international.org/wp-content/uploads/ECMA-376-3_5th_edition_december_2015.zip) |
| ECMA-376 第 4 部分 *Transitional Migration Features* | 5th edition，2016-12 | **Transitional** 词表（含 VML）；ECMA 页面注明“4 个部分中只有第 2 部分在最近一版标准中修订” | [Part 4 zip](https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip) |
| ISO/IEC 29500-1:2016 | 4th edition，2016-11，5024 页；2022 年复审确认仍有效，正被 FDIS 29500-1 取代 | 与 ECMA-376 Part 1 5th 同内容；Strict 词表 | [ISO 页面](https://www.iso.org/standard/71691.html) |
| ISO/IEC 29500-2:2021 | 3rd edition，2021-03 | OPC；包级 XML 命名空间固定使用 `schemas.openxmlformats.org`，不随 Strict/Transitional 内容词表切换（见 4.4） | [ISO 页面](https://www.iso.org/standard/77818.html) |
| ISO/IEC 29500-3:2015 | 2015-07 | Markup Compatibility | [ISO 页面](https://www.iso.org/standard/65533.html) |
| ISO/IEC 29500-4:2016 | 2016-11 | Transitional Migration Features | [ISO 页面](https://www.iso.org/standard/71692.html) |
| MS-DOCX | 23.0（2026-08-18） | *Word Extensions to the Office Open XML (.docx) File Format*：Word 对 w 命名空间的扩展、新部件（commentsExtended/people/commentsIds/commentsExtensible）、compatSetting 语义、扩展 schema 附录 | [MS-DOCX](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd) · [Appendix A 全量 schema](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/d0a2e301-0ff7-4e9e-9bb7-ff47070dce0a) |
| MS-OI29500 | 25.0（2026-08-18） | *Office Implementation Information for ISO/IEC 29500 Standards Support*：逐条记录 Word/Excel/PowerPoint 与标准的差异与实现细节 | [MS-OI29500](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/) |
| MS-ODRAWXML | 34.0（2026-02-17） | *Office Drawing Extensions to Office Open XML*：DrawingML 全部 Microsoft 扩展命名空间（a14/a15/a16/c15/cx/asvg/am3d/wps/wpg…） | [MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de) |
| MS-OE376 | 当前版（2026） | *Extensions to ECMA-376*：Microsoft 对 ECMA-376 标准本身的扩展说明 | [MS-OFFSTANDLP 总目录](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) |
| MS-OFFCRYPTO | 当前版 | *Office Document Cryptography Structure*：加密（agile/standard）、IRM、OOXML 数字签名 | [MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083) |
| MS-CFB | 当前版 | *Compound File Binary File Format*：OLE 复合文档容器（`.doc`、`vbaProject.bin`、OLE 对象） | [MS-CFB](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-cfb/53989ce4-7b05-4f8d-829b-d08d6148375b) |
| MS-OVBA | 当前版 | *Office VBA File Format*：`vbaProject.bin` 内部结构 | [MS-OVBA](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/575462ba-bf67-4190-9fac-c275523c75fc) |
| MS-OSHARED | 当前版 | *Office Implementation Information for Common File Format Structures*：跨格式公共部分 | [MS-OSHARED](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-oshared/d93502fa-5b8f-4f47-a3fe-5574046f4b8d) |
| Unicode / OpenType / W3C | Unicode 现行版（写作时 17.0）；OpenType 1.9+ | UAX #9/#11/#14/#24/#29；OpenType 特性；XML 1.0 / Namespaces / XSD 1.0 | 见第 2.4 节与第 9 节 |

> **版本陷阱**：ECMA-376 四个部分并非同一时间修订——Part 2 是 2021-12，Part 1/4 是 2016-12，Part 3 是 2015-12。ISO 号与 ECMA 号一一对应但年份不同。任何“基于 ECMA-376 5th edition”的说法都必须精确到 **部分 + 版本日期**。写作时的最新修正见 [ECMA-376 官方页面](https://ecma-international.org/publications-and-standards/standards/ecma-376/)（页面同时提供 1st–4th 版历史存档 zip）。

### 1.3 三类事实的区分（本文档的诚实性规则）

本文档严格区分三类事实，任何结论都归入其中一类：

1. **标准规定**（normative）：ECMA-376 / ISO 29500 条款、schema 文件、MS-* 规范条款。用“标准要求/标准定义/`XSD` 声明”表述。
2. **Word 实现行为**（implementation）：MS-OI29500 逐条记录、MS-DOCX 扩展、实测 Word 行为。用“Word 会/Word 写/Word 忽略”表述，并尽量给出规范条款出处。
3. **应用层/渲染层行为**（application）：分页、断行、字体度量、字形整形等由 Word 专有布局引擎（Uniscribe/DirectWrite 之上的 Word 排版器）完成，**不在任何公开规范的可判定范围内**。用“不可由 OOXML 精确指定”“以 Word 渲染为准”表述。

**禁止**：把“Word 实际写出的集合”说成“OOXML 全量”，或把“标准词表”说成“Word 支持的全部”。两者关系（包含但不相等）在第 12 节用机械统计给出定量结论。

---

## 2. 规范地图：一手来源与可访问性

### 2.1 ECMA-376（免费、权威、含 schema）

ECMA 提供 **免费下载** 的完整标准 PDF 与附带 schema（XSD 与 RELAX NG 两种形式）：

- 第 1 部分 zip 内含：`Ecma Office Open XML Part 1 - Fundamentals And Markup Language Reference.pdf`、`OfficeOpenXML-XMLSchema-Strict.zip`（21 个 XSD）、`OfficeOpenXML-RELAXNG-Strict.zip`、`OfficeOpenXML-WordprocessingMLArtBorders.zip`（段落边框花饰图）、`OfficeOpenXML-DrawingMLGeometries.zip`（预设形状几何）、`OfficeOpenXML-SpreadsheetMLStyles.zip`。
- 第 4 部分 zip 内含：Transitional 的 PDF、`OfficeOpenXML-XMLSchema-Transitional.zip`（26 个 XSD，含 5 个 VML XSD）、`OfficeOpenXML-RELAXNG-Transitional.zip`。
- 第 2 部分 zip 内含：OPC PDF、`OpenPackagingConventions-XMLSchema.zip`（4 个 XSD：contentTypes/relationships/coreProperties/digSig）、RELAX NG 版。
- 第 3 部分 zip 内含：MCE PDF（该部分的 schema 以内嵌 RELAX NG/NVDL 形式给出，见 [Part 3 附录 B](https://ecma-international.org/wp-content/uploads/ECMA-376-3_5th_edition_december_2015.zip)）。

下载入口：[ECMA-376 官方页面](https://ecma-international.org/publications-and-standards/standards/ecma-376/)。另有一份官方 [OOXML 概览白皮书](https://ecma-international.org/wp-content/uploads/OpenXML-White-Paper.pdf)。

### 2.2 ISO/IEC 29500

四部分由 ISO 销售（付费；内容与 ECMA-376 对应部分相同，但注意 **ISO 版 OPC 命名空间使用 `purl.oclc.org`**，见 4.6）。ISO 页面可免费预览摘要与生命周期状态：

- [ISO/IEC 29500-1:2016](https://www.iso.org/standard/71691.html)（状态：Published；2022-09 起标记“to be revised”，将被 [FDIS 29500-1](https://www.iso.org/standard/85626.html) 取代——预计未来有第 5 版）
- [ISO/IEC 29500-2:2021](https://www.iso.org/standard/77818.html)
- [ISO/IEC 29500-3:2015](https://www.iso.org/standard/65533.html)
- [ISO/IEC 29500-4:2016](https://www.iso.org/standard/71692.html)

技术委员会：ISO/IEC JTC 1/SC 34（[ISO 页面](https://www.iso.org/committee/45374.html)）。

### 2.3 Microsoft Open Specifications（Word 现实闭包的权威来源）

Microsoft 通过 [MS-OFFSTANDLP：Office Standards 总目录](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) 发布全部 Office 格式规范，每个规范提供 **PDF/DOCX 下载**。与 Word 文档生成直接相关的规范族：

| 规范 | 主题 | 与 Word 生成的关系 |
|---|---|---|
| **MS-DOCX** | Word 对 OOXML 的扩展（元素、部件、compatSetting 语义、扩展 schema 附录） | **核心**：Word 写出的 `.docx` 中所有非 ECMA-376 内容都在此定义 |
| **MS-OI29500** | Microsoft Office 实现 ISO/IEC 29500 的逐条说明（读取/写入行为、已知差异） | **核心**：回答“Word 到底读什么/写什么/忽略什么” |
| **MS-ODRAWXML** | DrawingML 全部 Microsoft 扩展命名空间与元素 | **核心**：形状、图表、SmartArt、Ink、SVG、3D 模型、动画等现代绘图的承载 |
| **MS-OE376** | 对 ECMA-376 的扩展总说明 | 扩展地图 |
| **MS-OEXTXML** | Office Shared Extensibility（共享扩展结构） | 共享部件/扩展点 |
| **MS-OWEXML** | Office Web Extensibility（Web 扩展部件） | Word 365 中的任务窗格/Web 扩展数据 |
| **MS-OFFCRYPTO** | 加密、IRM、数字签名 | 受保护文档、签名文档 |
| **MS-CUSTOMUI / MS-CUSTOMUI2** | Ribbon（功能区）自定义 XML（`customUI`/`customUI14` 部件） | `.docm`/模板中的 UI 定制 |
| **MS-OFFMACRO / MS-OFFMACRO2** | 宏（docm/dotm）文件格式、`vbaProject.bin` 包装 | 宏文档 |
| **MS-OVBA** | VBA 工程内部结构 | 宏内容本身 |
| **MS-CFB** | OLE 复合文档容器 | `.doc` 旧格式、OLE 嵌入对象、vbaProject |
| **MS-OSHARED** | 跨格式公共结构 | OPC 公共部分、属性 |
| **MS-OINTXML** | Office Intelligence / observations 部件 | 遥测类数据 |
| **MS-OREACTXML** | 批注 reactions（表情回应）扩展 | 现代批注长尾 |
| **MS-OTASKXML** | 文档任务（tasks）扩展 | 协作长尾 |

> **关键结论**：Word 写出的 XML 是“标准词表 ∪ Microsoft 扩展词表 ∪ 各规范之间的组合”的开放世界。**任何单一规范都不能作为“全标签”闭包**；可审计的闭包是上述规范的并集（第 12 节给出各闭包的数字与复现方法）。

### 2.4 其他必需的一手来源

- **Unicode**：[最新版本](https://www.unicode.org/versions/latest/)；双向算法 [UAX #9](https://www.unicode.org/reports/tr9/)；East Asian Width [UAX #11](https://www.unicode.org/reports/tr11/)；断行 [UAX #14](https://www.unicode.org/reports/tr14/)；脚本属性 [UAX #24](https://www.unicode.org/reports/tr24/)；文本分段 [UAX #29](https://www.unicode.org/reports/tr29/)。
- **OpenType**：[OpenType 规范](https://learn.microsoft.com/en-us/typography/opentype/spec/) 与[特性列表](https://learn.microsoft.com/en-us/typography/opentype/spec/featurelist)（字形整形、特性应用是 Word 排版的关键但 OOXML 无法精确控制的部分）。
- **W3C**：[XML 1.0](https://www.w3.org/TR/xml/)（第 5 版）、[XML Namespaces 1.0](https://www.w3.org/TR/xml-names/)、[XML Schema 1.0](https://www.w3.org/TR/xmlschema-1/)（schema 结构基础）。
- **RELAX NG**：[RELAX NG 规范](https://relaxng.org/spec-20011203.html)（ECMA-376 同时发布 RELAX NG 形式的 schema）；NVDL 见 [ISO/IEC 19757-4](https://www.iso.org/standard/38615.html)（MCE 部分以内嵌 NVDL+RELAX NG 定义）。
- **Dublin Core**：[DCMI 术语](https://www.dublincore.org/specifications/dublin-core/dcmi-terms/)（`docProps/core.xml` 的 `dc:` 词汇来源）。
- **Word 应用文档**：[Word VBA 对象模型](https://learn.microsoft.com/en-us/office/vba/api/overview/word)（描述“用户功能”的官方入口，非格式规范）。
- **CSV**：[RFC 4180](https://www.rfc-editor.org/rfc/rfc4180)（邮件合并数据源常见格式）。

## 3. Word 完整功能矩阵

> 矩阵把「用户能感知的 Word 功能」映射到「OOXML 承载」。列说明：
> - **承载**：包部件/命名空间/关键元素（术语在后文展开，此处可先行跳读）；
> - **生成难点**：从生成器（我们的 DSL/IR→OOXML）角度最大的坑；
> - **保真风险**：round-trip（Word 打开再保存）或跨版本时最容易丢/变的内容；
> - **优先级**：建议的 v1 支持顺序（H=首批，M=第二批，L=后置或 escape hatch 兜底）。
>
> 这是「用户功能」视角的完整清单；「标签/属性边界」的机械清单见第 12 节。

**三类能力标注（避免把 Word 产品 UI 与可生成文件格式混为一谈）**：

- **① OOXML 持久化语义**：功能最终落在 OOXML 里，DSL 可直接生成——本矩阵默认指这一类；
- **② Word 操作**：操作会生成/更新 OOXML，但操作本身不在文件里（分页/重排、域更新、比较合并、邮件合并执行、拼写/语法检查、导出 PDF/打印、目录更新）；生成器只能“埋种子”（如 `w:updateFields`），不能替 Word 执行；
- **③ 云/应用服务**：共同创作会话、AutoSave/版本历史、Copilot/Editor/Dictation/Translate 等不在任何文件格式内，**不属于 OOXML 能力**。

矩阵中 ② 类功能标注为“渲染层/Word 行为”，③ 类不列入。

### 3.1 内容输入与基本结构

| 用户功能 | 承载（部件/命名空间/关键元素） | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 纯文本段落 | `word/document.xml` 的 `w:p` > `w:r` > `w:t`；`xml:space="preserve"` | 空白保留；尾随空格；`w:t` 的 XML 转义 | 低（Word 原样保留文本） | H |
| 段落/字符直接格式 | `w:pPr`（`w:jc`、`w:ind`、`w:spacing`、`w:shd`…）、`w:rPr`（`w:rFonts`、`w:sz`、`w:color`、`w:b`…） | 属性取值单位（twips/`%`/`auto`）；默认值继承 | 中（Word 会规范化部分属性） | H |
| 样式化（段落/字符/表格/编号样式） | `word/styles.xml`：`w:style`（`w:type`、`w:basedOn`、`w:next`、`w:link`）、`w:docDefaults`、`w:latentStyles` | 样式层级、ID 唯一、内置样式名（如 `Heading1`）的语义锚点 | **高**（Word 对内置样式有特殊处理） | H |
| 项目符号/编号列表 | `word/numbering.xml`：`w:abstractNum`/`w:num`/`w:lvl`（`w:numFmt`、`w:lvlText`、`w:lvlJc`、`w:start`）及图片项目符号 `w:numPicBullet` | 多级编号的 numId/ilvl 映射；后续段落的编号延续 | 中高（编号 bug 是 Word 生态常见问题） | H |
| 多级/混合编号 | `w:lvl w:ilvl`；`w:isLgl`（legal 编号）；`w:lvlRestart`（部分版本） | 重启语义、跨样式共享 abstractNum | 高 | M |
| 表格 | `w:tbl`/`w:tr`/`w:tc`；`w:tblGrid`、`w:tblPr`（`w:tblW`、`w:jc`、`w:tblBorders`、`w:shd`、`w:tblLayout`）；`w:tcPr`（`w:gridSpan`、`w:vMerge`、`w:tcW`、`w:vAlign`） | 列宽计算（`tblLayout` fixed/autofit）；合并单元格；嵌套表格；表格内段落 | 中（Word 会重算布局） | H |
| 浮动表格 | `w:tblPr/w:tblpPr`（`w:tblpX`、`w:tblpY`、`w:horzAnchor`、`w:tblOverlap`） | 锚点坐标语义 | 中 | M |
| 图片插入 | `w:drawing` > `wp:inline`/`wp:anchor` > `a:graphic` > `a:graphicData` > `pic:pic`；图片部件 `word/media/imageN.*` | 图片尺寸（EMU/`a:ext`）；DPI 元数据；裁剪（`a:srcRect`） | 中（尺寸精度） | H |
| 超链接 | `w:hyperlink r:id`（外部）/ `w:anchor`（书签）；关系类型 `hyperlink` | 相对/绝对地址；`w:history`/`w:tooltip` | 低 | H |
| 分页符/换行 | `w:br`（`w:type="page"`/`textWrapping`/`column`）；`w:lastRenderedPageBreak` | Word 重排版后分页符位置变化 | 中（**分页由 Word 布局引擎决定**） | H |
| 文本方向/竖排 | `w:textDirection`（`tbRl` 等）；CJK 竖排版式 | 纵横混排（`w:vertAlign`、`w:em`） | 中 | M |
| 段落重排（悬挂缩进等） | `w:ind`（`w:firstLine`、`w:hanging`、`w:left/right/start/end`） | start/end 与 left/right 的 RTL 差异 | 低中 | H |
| 制表位 | `w:tabs`/`w:tab`（`w:val`、`w:pos`、`w:leader`） | 位置计算；`w:tab` 内联 | 低 | H |

### 3.2 页面与版式

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 页面设置（纸张/边距/方向） | `w:sectPr`：`w:pgSz`、`w:pgMar`、`w:pgNumType` | 单位换算（twips/EMU/points）；镜像边距 | 低 | H |
| 分节（节属性不同） | 段落级 `w:pPr/w:sectPr`（节尾）与 `w:body/w:sectPr`（末节） | 节边界放置规则 | 低中 | H |
| 页眉/页脚 | `word/headerN.xml`、`word/footerN.xml`；`w:headerReference`/`w:footerReference`（`w:type`：`default`/`first`/`even`） | 奇偶页、首页不同；节的引用关系 | 低中 | H |
| 页码域 | 页眉/页脚中 `PAGE`/`NUMPAGES`/`SECTIONPAGES` 域 | 域代码字符串的转义 | 低 | H |
| 多栏 | `w:cols`（`w:num`、`w:space`、`w:sep`） | 栏间分隔线、栏宽计算 | 中 | M |
| 行号 | `w:lnNumType` | 重启范围 | 中 | M |
| 字符网格（CJK） | `w:docGrid`（`w:type="lines"`/`linesAndChars`、`w:linePitch`、`w:charSpace`） | 网格与字体耦合 | 高 | L |
| 页面边框/底纹 | `w:pgBorders`（`w:top`/`w:left`/`w:bottom`/`w:right`，各自以 `w:val` 选择线型或 art border）；页面底纹 `w:background` | 艺术边框枚举、距页面/文字的 `w:offsetFrom` | 中 | M |
| 水印 | 页眉部件内 VML 形状 + `w10:wrap type="topAndBottom"`（Word 无标准水印元素） | 无标准元素，Word 用页眉+VML 实现 | **高**（多种写法并存） | L |
| 打印设置 | `word/printerSettings/printerSettings1.bin`（二进制）、`w:displayBackgroundShape`、`w:printTwoOnOne`、`w:bookFoldPrinting` | 二进制部件需原样透传 | 低（透传即可） | L |
| 打印/分页差异 | 无（渲染层） | Word 分页结果与 LibreOffice/其他渲染器不同 | 不可消除 | — |

### 3.3 引用、目录与自动化

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 书签 | `w:bookmarkStart`/`w:bookmarkEnd`（`w:id`、`w:name`） | id 唯一性；隐藏书签（`_Toc*`、`_Ref*`） | 低中 | H |
| 交叉引用 | `REF`/`PAGEREF`/`NOTEREF` 域 + 书签 | 域结果缓存 vs 打开时更新 | 中 | M |
| 目录 | `TOC \o` 域（或结构化 `w:sdt` + `w:docPartGallery="Table of Contents"`）；`word/settings.xml` 的 `w:updateFields` | 目录项由 Word 打开时生成；标题样式识别 | **高**（缓存与实时结果不一致） | M |
| 题注（图表编号） | `SEQ` 域 + `w:captions` | 序列重启 | 中 | M |
| 公式域（表格内计算） | `=FORMULA` 域（`w:fldChar`/`w:instrText`） | 语法转义 | 低 | L |
| 域通用机制 | `w:fldSimple`；`w:fldChar`（`begin`/`separate`/`end`）+ `w:instrText` + `w:fldData` | 缓存结果（`w:t`）与指令的一致性；嵌套域 | 中高 | H（先做 fldSimple） |
| 文档属性域 | `DOCPROPERTY`、`STYLEREF`、`USERNAME`… | 同域通用 | 低 | M |
| 索引/引文目录 | `INDEX`、`TOA`、`TOC \h \z \u` 变体 | 与 TOC 类似 | 中 | L |

**项目 v0.14 可执行边界**：DSL 的逻辑 bookmark 名先解析为 typed handle，不直接成为 `w:name`。LIR 按声明顺序生成 `w:id="0"..` 和 `w:name="DslBookmark1"..`，在同一段落的 run boundary 写配对的 `w:bookmarkStart`/`w:bookmarkEnd`；marker 可位于 main、header、footer story，footnote/endnote 禁止声明。`word.ref`/`word.page_ref` 分别生成带 `\h` 的 dirty `REF`/`PAGEREF` simple field，不伪造 cached result，并按现有规则请求 `w:updateFields`。书签 marker 本身属于 containing story XML，不新增 part、relationship 或 content type；跨段 range、用户 lexical name、任意 switch、题注 `SEQ`/label 尚未开放。

### 3.4 注释与协作

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 批注（传统） | `word/comments.xml`：`w:comment`（`w:author`、`w:date`、`w:initials`）+ `w:commentRangeStart/End` + `w:commentReference` | 锚定范围；跨段落 | 中 | M |
| 批注回复（现代批注） | `commentsExtended.xml`：`w15:commentsEx/w15:commentEx`（`paraId`/`paraIdParent`/`done`）；`people.xml`：`w15:person`；`commentsIds.xml`：`w16cid:commentId`（`paraId`/`durableId`）；`commentsExtensible.xml`：`w16cex:commentExtensible` | 线程/回复树、跨部件 ID 映射与版本分层 | **高**（Word 365 现代批注） | L |
| 批注 reactions | [MS-OREACTXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) 定义的新部件 | 长尾 | L |
| 修订（跟踪更改） | `w:ins`/`w:del`/`w:moveFrom`/`w:moveTo`；`w:rPrChange`/`w:pPrChange`/`w:tblPrChange`/`w:sectPrChange`/`w:cellIns`/`w:cellDel`/`w:cellMerge` | 修订嵌套与撤销语义 | **高**（Word 对修订的合并规则复杂） | L |
| rsid（会话标识） | `w:rsidR`、`w:rsidRPr`、`w:rsidDel`、`w:rsidP`、`w:rsidTr`、`w:rsidSect`；`w:settings/w:rsids` | 生成器可省略，Word 会补 | 低 | M |
| 批注/修订人员 | `word/people.xml`（`w15:person`） | 与 commentsExtended 联动 | 中 | L |

**项目 v0.15 可执行边界**：DSL 以 `[[comment(author:, initials:) [anchor] { body }]]` 表达传统批注；anchor 是 main story 内单段、非空的 inline range，body 是独立、非空的 comment story。LIR 按源码声明顺序分配 `w:id="0"..`，正文生成同 ID 的 `w:commentRangeStart`/`w:commentRangeEnd`，并在 end 后立即生成 `w:commentReference`；`word/comments.xml` 保存同 ID 的 `w:comment@author`、可选 `@w:initials` 与 block body。package 按需加入 comments content type、main-document relationship，以及 body 图片的 comments-part 局部 relationship；body 中 dirty field 参与现有 `w:updateFields` 聚合。

该 profile 故意不伪造 `w:date`，也不生成 reply/thread、resolved 状态、people、commentsExtended、commentsIds、commentsExtensible、reaction 或 durable ID。comment 禁止出现在 header/footer、footnote/endnote 与 comment body，且当前不开放跨段/跨 story anchor；这些限制在 emission 前诊断。现代批注必须作为显式 Word 365 extension profile 后续实现，不能由 legacy comment 数据静默推导。

**项目 v0.16 可执行边界**：DSL 以 `[[revision(kind: insert|delete, author:, date:) [content]]` 表达已有的 insertion/deletion markup；range 必须是 main story 内单段、非空的 inline 内容，允许现有字符格式但拒绝 field、bookmark、comment、note、nested revision 和其他 story。Core/HIR/MIR 使用各自 typed revision ID/catalog，MIR 在 containing story 中生成配对 run-boundary events；LIR 按源码注册顺序稳定分配 `w:id="0"..`，保留 author 与可选的严格 RFC 3339 date。emitter 对 insert 写 `w:ins` 且内部保持 `w:t`，对 delete 写 `w:del` 且将内部文本 run 改写为 `w:delText`，run properties 与 `xml:space` 继续保留。

该 profile 只持久化已有修订，不自动生成 `w:settings/w:trackRevisions`；后者是控制 Word 后续编辑行为的独立 document policy。moveFrom/moveTo、run/paragraph/table/row/cell/section/numbering property changes、`cellIns`/`cellDel`/`cellMerge`、rsid、接受/拒绝修订及现代协作 metadata 仍未开放，不能由 insert/delete 数据静默推导。

### 3.5 保护、权限与安全

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 编辑/写保护（只读/批注/修订/表单） | `w:settings/w:documentProtection` 与 `w:writeProtection`；现行属性组 `w:algorithmName`/`w:hashValue`/`w:saltValue`/`w:spinCount`，Transitional 兼容组 `w:cryptProviderType`/`w:cryptAlgorithmClass`/`w:cryptAlgorithmSid`/`w:cryptSpinCount`/`w:hash`/`w:salt` | 哈希校验算法与旧格式兼容；**只防编辑，不是机密性加密** | 中 | M |
| 编辑权限范围 | `w:permStart`/`w:permEnd`（同一 `w:id` 配对；`w:ed`/`w:edGrp` 指定编辑者或组） | 范围锚定与 ID 配对 | 中 | M |
| 窗体/内容控件锁定 | `w:sdtPr/w:lock`（`w:val="sdtContentLocked"` 等） | 与保护联动 | 中 | M |
| 密码加密（机密性） | **非普通 OPC**：外层 OLE CFB 容器，内含 `EncryptedPackage`/`EncryptionInfo`（agile 加密），定义见 [MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083) | 生成器需专门加密模块；无法与常规 OPC 生成共用一条路径 | 高 | L |
| 信息权限管理 IRM | MS-OFFCRYPTO 定义的权限数据 | 依赖服务 | L |
| 个人信息清除 | `w:settings/w:removePersonalInformation`；`cp:lastModifiedBy` 清空 | 简单 | 低 | L |
| 数字签名 | OPC 签名部件（`_xmlsignatures/*`、`origin.sigs`）+ `opc-digSig.xsd`；关系类型 `digital-signature/origin`、`digital-signature/signature` | 对包部件逐项签名；**任何重写都会使签名失效** | 高（签名验证依赖 Word） | L |

### 3.6 数据驱动与结构化内容

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 内容控件（SDT） | `w:sdt`/`w:sdtPr`/`w:sdtContent`；标准类型 `w:comboBox`/`w:dropDownList`/`w:date`/`w:picture`/`w:text` 等；复选框是 `w14:checkbox`，重复节是 `w15:repeatingSection` | 控件类型与版本矩阵；与 customXml 绑定 | 中高 | M |
| 旧式表单域 | 复杂域的 `w:fldChar` 内嵌 `w:ffData`，含 `w:textInput`/`w:checkBox`/`w:ddList`、`w:entryMacro`/`w:exitMacro` | 与 SDT 完全不同的 legacy 模型；域状态和宏引用 | 高 | L |
| 自定义 XML 数据存储 | `customXml/itemN.xml` + `itemPropsN.xml`（`ds:datastoreItem ds:itemID`）；`w:dataBinding` 引用 | GUID；与内容控件联动 | 中 | M |
| 自定义 XML 范围/修订 | 标准 `w:customXmlInsRangeStart/End`、`w:customXmlDelRangeStart/End`；Word 2010 扩展 `w14:customXmlConflictInsRangeStart/End`（[MS-DOCX §2.6.1](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)） | 冲突标记是 Word 专有且位于 w14 命名空间 | 中 | L |
| 文档变量 | `w:settings/w:docVars`/`w:docVar` | 简单 | 低 | M |
| 邮件合并 | `w:settings/w:mailMerge`（`w:mainDocumentType`、`w:dataSource`、`w:query`、`w:destination`…）+ 正文 `MERGEFIELD` 域 + `w:recipients` 部件（关系类型 `mailMergeRecipientData`） | 数据源类型（表/查询/外部）；合并结果 vs 域 | 中高 | L |
| 主/子文档 | `w:subDoc` + 关系类型 `subDocument` | 拆分文档引用 | 中 | L |
| 文档结构图/导航 | 基于标题样式 + `w:outlineLvl` | 简单 | 低 | H |

### 3.7 媒体、对象与嵌入

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 图表 | 经典图表：`word/charts/chartN.xml`（`c:chartSpace`），系列可用 `c:numRef`/`c:strRef` 与缓存并可由 `c:externalData` 指向内嵌 xlsx；新型图表：独立 ChartEx 部件 `cx:chartSpace` | 图表结构/样式/缓存/工作簿引用需一致；ChartEx 是另一套模型 | **高**（Word 图表是独立对象） | L |
| SmartArt | 文档内 `dgm:relIds` 引用 `word/diagrams/dataN.xml`（`dgm:dataModel`）及 layout/quickStyle/colors 部件；另有 `dgm14`/`dsp` 扩展 | 布局算法在 Word 内 | **高** | L |
| 文本框 | DrawingML `wps:wsp`（`wps:txbx` > `w:txbxContent`）或 VML `v:textbox` | 文本框是独立 story（可含完整段落流） | 中高 | M |
| 形状（自选图形） | 现代 Word：`w:drawing` > `wps:wsp`/`wpg:wgp`；旧式 Word：`w:pict/v:shape` | DrawingML 几何（`a:prstGeom`/`a:custGeom`）、调整手柄、VML 兼容 | 中高 | M |
| 公式（数学） | `m:oMath`（OMML）；`w:settings/m:mathPr`（`m:mathFont` 等） | OMML 内容模型复杂；线性格式互转 | **高** | L |
| OLE 嵌入对象 | `w:object` 内的 `o:OLEObject` + `word/embeddings/oleObjectN.bin`（CFB）；关系类型 `oleObject` | 二进制透传；`o:OLEObject` 的 `ShapeID`/`ProgID`/`ObjectID` | 中（透传） | L |
| ActiveX 控件 | `w:control`（`w:name`、`w:shapeid`）+ `w:object`；关系类型 `control` | 需要 GUID/CLSID | 中 | L |
| 嵌入 OOXML 包 | 关系类型 `package`（EmbeddedPackage，嵌入 docx/xlsx/pptx） | 二进制透传 | 低（透传） | L |
| 音频/视频 | 关系类型 `media` + `a:videoFile` | 简单透传 | 低 | L |
| SVG / Ink / 3D 模型 | [MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de) 扩展：`asvg`/`aink`/`am3d`/`aanim` | Word 365 新式对象 | **高** | L |
| alt 文本（无障碍） | `wp:docPr` 的 `descr`/`title` 属性（DrawingML）；`w:tblCaption`/`w:tblDescription`；VML 的 `title`/`o:title` 属性 | 简单 | 低 | M |

### 3.8 语言、历史兼容与扩展生态

| 用户功能 | 承载 | 生成难点 | 保真风险 | 优先级 |
|---|---|---|---|---|
| 复杂脚本（阿拉伯/希伯来等） | `w:rPr/w:cs`、`w:bidi`、`w:rtl`、`w:lang`（`w:bidi`）、`w:dir` | 双向文字逻辑顺序 vs 显示顺序 | **高** | M |
| 拼音/注音（ruby） | `w:ruby`（`w:rubyPr` + `w:rt`（注音 run）+ `w:rubyBase`（基准 run）；`w:rubyAlign`、`w:hps`、`w:hpsRaise`） | 对齐方式、字号关系 | 中 | M |
| 东亚版式（标点压缩/避头尾） | `w:settings` 兼容开关（`w:strictFirstAndLastChars`、`w:noLineBreaksAfter`…）；`w:overflowPunct`、`w:topLinePunct` | 与字体度量耦合 | 中 | L |
| 字体嵌入 | `w:settings/w:embedTrueTypeFonts` + `w:fonts`（`w:font` 含 `w:embedRegular`/`w:embedBold`… 关系 `font`） | 字体文件二进制；许可 | 中 | L |
| 主题（颜色/字体/效果） | `word/theme/themeN.xml`：`a:themeElements`（`clrScheme`/`fontScheme`/`fmtScheme`）；`w:clrSchemeMapping` | 主题引用链（theme → style → run） | 中高 | M |
| 兼容模式/兼容开关 | `w:settings/w:compat` + `w:compatSetting`（`w:name`/`w:uri`/`w:val`，如 `compatibilityMode`；全部开关语义见 [MS-DOCX §2.3](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)） | 开关语义影响版式 | **高** | L |
| VML（旧图形） | `w:pict` > `v:shape`/`v:group`/`v:image` + `o:`/`w10:` 命名空间 | 新旧绘图双轨 | **高** | L |
| 旧 .doc 格式 | CFB 二进制（非 XML） | 不生成 | — | L（仅读） |
| HTML 导入（altChunk） | `w:altChunk` + 关系类型 `aFChunk`；内容类型 `text/html` 等 | Word 打开时转换 HTML | 中高 | L |
| 宏（docm/dotm） | `word/vbaProject.bin`（CFB，[MS-OVBA](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/575462ba-bf67-4190-9fac-c275523c75fc)）；`[Content_Types].xml` 用 `vnd.ms-office.vbaProject` | 二进制透传；宏安全设置 | 低（透传） | L |
| 功能区自定义 | `customUI`/`customUI14` 部件（[MS-CUSTOMUI](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)） | 模板相关 | 低 | L |
| 构建基块/库 | `word/glossary/document.xml`（`w:glossaryDocument`、`w:docPart*`） | 与 docPartGallery 联动 | 中 | L |
| 文档属性（内置/自定义） | `docProps/core.xml`（`cp:`/`dc:`）、`docProps/app.xml`（`ep:`）、`docProps/custom.xml`（`ctp:` + `vt:`） | 属性类型（variant） | 低 | M |
| 模板引用 | `w:settings` 关系 `attachedTemplate`（`.dotm`/`.dotx`） | 模板链 | 低 | L |

## 4. OPC：包、部件、关系、内容类型、签名

### 4.1 包模型（Part 2）

OPC（Open Packaging Conventions，[ECMA-376 Part 2（5th，2021-12）](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip) = [ISO/IEC 29500-2:2021](https://www.iso.org/standard/77818.html)）定义三个核心概念：

- **包（Package）**：一个 ZIP 容器（OPC 规定 ZIP 约束：每个部件是 ZIP 项，条目名即部件名，必须用 `[Content_Types].xml` 声明内容类型）。
- **部件（Part）**：包内一个命名条目（如 `/word/document.xml`），有内容类型（content type）。部件分 **XML 部件**（如 `word/document.xml`）与 **二进制部件**（如 `word/media/image1.png`、`word/vbaProject.bin`）。
- **关系（Relationship）**：从源部件到目标部件的**有向命名边**（`Id`/`Type`/`Target`/`TargetMode`），把内容与资源的“类型语义”从 XML 内容中剥离。目标可以是包内部件（内部关系）或外部 URI（`TargetMode="External"`，如超链接）。

一个 `.docx` 包的最小结构：

```
[Content_Types].xml          ← 全部内容类型的声明（Default 扩展名映射 + Override 精确路径映射）
_rels/.rels                  ← 包级关系（到主文档部件 officeDocument、docProps/* 等）
word/document.xml            ← 主文档部件（唯一一个“正文”故事）
word/_rels/document.xml.rels ← 主文档部件的出边关系（styles/settings/media/…）
docProps/core.xml, app.xml   ← 文档属性
word/styles.xml, settings.xml, numbering.xml, theme/theme1.xml, fontTable.xml, …
```

- 内容类型命名空间 `http://schemas.openxmlformats.org/package/2006/content-types`，根元素 `Types`，子元素 `Default`（`Extension`→`ContentType`）与 `Override`（`PartName`→`ContentType`）。同扩展名只能有一个 `Default`；部件名不能同时命中冲突声明。schema：`opc-contentTypes.xsd`。
- 关系命名空间 `http://schemas.openxmlformats.org/package/2006/relationships`，根元素 `Relationships`/`Relationship`。schema：`opc-relationships.xsd`。
- 核心属性命名空间 `http://schemas.openxmlformats.org/package/2006/metadata/core-properties`，根元素 `coreProperties`，子元素用 `dc:`/`dcterms:`/`cp:` 前缀（[DCMI 术语](https://www.dublincore.org/specifications/dublin-core/dcmi-terms/)）。schema：`opc-coreProperties.xsd`。

上述 4 个 OPC schema（contentTypes/relationships/coreProperties/digSig）合计 **19 个元素名、9 个属性名、9 个全局元素**（本研究的机械统计，口径见第 12 节）。

### 4.2 Word 包部件与关系类型速览

关系类型（`http://schemas.openxmlformats.org/officeDocument/2006/relationships/*`，简称 `reltype`）是 OPC 中“类型语义”的载体。Word 常用关系类型与对应部件：

| 关系类型（后半段） | 源 → 目标 | 说明 |
|---|---|---|
| `officeDocument` | 包根 → `word/document.xml` | 主文档部件；包级关系 |
| `styles` / `settings` / `numbering` / `theme` / `fontTable` / `webSettings` | 主文档 → 各部件 | 核心引用部件 |
| `header` / `footer` | 主文档/节 → `word/headerN.xml` / `footerN.xml` | 页眉/页脚部件 |
| `footnotes` / `endnotes` / `comments` / `commentsExtended` / `commentsIds` / `commentsExtensible` / `people` | 主文档 → 对应部件 | 注释体系（commentsExtended 等为 Word 扩展，[MS-DOCX §2.1](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)） |
| `image` / `media` | 主文档/页眉 → `word/media/*` | 图片与媒体 |
| `hyperlink` | 任意位置 → 外部 URI（`TargetMode=External`） | 超链接 |
| `chart` / `diagramData` / `diagramLayout` / `diagramQuickStyle` / `diagramColors` / `diagramDrawing` | 主文档 → `word/charts/*`、`word/diagrams/*` | 图表与 SmartArt |
| `oleObject` / `control` / `package` / `aFChunk` | 主文档 → `word/embeddings/*`、`word/activeX/*`、内嵌包、`word/afchunk/*` | 嵌入对象/ActiveX/嵌入 OOXML/altChunk |
| `subDocument` / `attachedTemplate` / `glossaryDocument` / `mailMergeRecipientData` / `printerSettings` / `font` / `customXml` | 主文档/设置 → 相应部件 | 子文档/模板/构建基块/邮件合并/打印/嵌入字体/customXml |
| `digital-signature/origin` / `digital-signature/signature` | 包根 → `_xmlsignatures/*` | OPC 数字签名（见 4.5） |
| `custom-properties` / `extended-properties` / `core-properties` | 包根 → `docProps/*` | 文档属性 |

> **机制要点**：关系是“谁声明的”而不是“全局的”——同一部件可被不同源以不同 reltype 引用（例如 `settings.xml` 的 `attachedTemplate` 与主文档的 `styles` 不同）。生成器必须维护 **PartGraph（部件图）+ RelationshipGraph（关系图）** 两套结构，且 reltype 是“从哪个部件出发”的类型，不是全局类型（第 13 节）。

### 4.3 内容类型速览

| 部件 | 内容类型（`application/vnd.openxmlformats-officedocument.*`） |
|---|---|
| 主文档 `document.xml` | `wordprocessingml.document.main+xml` |
| 页眉/页脚 | `wordprocessingml.header+xml` / `wordprocessingml.footer+xml` |
| 样式/设置/编号/字体表/Web 设置 | `wordprocessingml.styles+xml` / `…settings+xml` / `…numbering+xml` / `…fontTable+xml` / `…webSettings+xml` |
| 脚注/尾注/批注 | `wordprocessingml.footnotes+xml` / `…endnotes+xml` / `…comments+xml` |
| 主题 | `theme+xml` |
| 图表/图表样式 | `drawingml.chart+xml` / `drawingml.chartStyle+xml` |
| SmartArt 四件套 | `drawingml.diagramData+xml` / `…diagramLayout+xml` / `…diagramStyle+xml` / `…diagramColors+xml` / `…diagramDrawing+xml` |
| 核心/扩展/自定义属性 | `opc.core-properties+xml` / `extended-properties+xml` / `custom-properties+xml` |
| 数字签名 | `application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml` |
| vbaProject | `application/vnd.ms-office.vbaProject`（宏） |
| 打印机设置 | `wordprocessingml.printerSettings`（二进制） |

完整清单见附录 E（含 Word 扩展部件）。

### 4.4 OPC 命名空间不随 Strict/Transitional 切换

这是最常见的混淆点，必须把“包级基础设施”与“内容词表”分开：

1. **OPC 固定命名空间**：`[Content_Types].xml`、`.rels`、core properties 与数字签名始终使用 `http://schemas.openxmlformats.org/package/2006/...`；我们机械解析的 [ECMA-376 Part 2 2021 OPC XSD](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip) 也只有这一族。Strict 并不存在 `purl.oclc.org/ooxml/opc/...` 的平行 OPC XSD。
2. **内容词表与 OfficeDocument 关系有两族**：Transitional 的 `w`/`a`/`c` 等主词表及关系 Type URI 使用 `schemas.openxmlformats.org/officeDocument/2006/...`；Strict 改用 `http://purl.oclc.org/ooxml/...`（如 `.../wordprocessingml/main`、`.../drawingml/main` 与 `.../officeDocument/relationships/officeDocument`）。[ECMA-376 Part 1（Strict）XSD](https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip) 证实 Strict `wml.xsd` 的 targetNamespace 是 `http://purl.oclc.org/ooxml/wordprocessingml/main`。
3. **Word 行为**：[MS-OI29500](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/) §2.1.37 记录 Word 2007/2010 忽略 `conformance` 属性（2010 需装 OOXML Strict Converter）；其嵌入包处理步骤也明确按 Strict/Transitional 选择两种 `officeDocument` 关系 Type URI，而包内 `.rels` 元素本身仍在固定 OPC 命名空间。

结论：**生成器默认产出 Transitional（schemas.openxmlformats.org）+ `conformance="transitional"`**；Strict 是一套平行词表（VML 与一批 legacy 元素不存在），不应在 v1 同时承诺（第 8 节）。

### 4.5 OPC 数字签名（Part 2）

OPC 数字签名在 [ECMA-376 Part 2](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip) 中定义，配套 schema `opc-digSig.xsd`（命名空间 `http://schemas.openxmlformats.org/package/2006/digital-signature`，全局元素 `SignatureTime`/`RelationshipReference`/`RelationshipsGroupReference`）。机制要点：

- 签名存于 `_xmlsignatures/origin.sigs` 与 `_xmlsignatures/sigN.xml`；
- 签名**逐部件/逐关系组**进行（按关系引用链选择被签名集合），包级关系类型 `digital-signature/origin` 与 `digital-signature/signature`；
- **任何包重写（即使内容不变，只要重打包）都会使签名失效**——round-trip 生成器必须对带签名包显式声明“签名不可保持”。
- 加密与签名细节的 Word 实现见 [MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083)。

### 4.6 文件格式边界（Word 生态 vs OOXML 可生成能力）

| 格式 | 载体 | 是否 OOXML | 生成器定位 |
|---|---|---|---|
| `.docx` / `.dotx`（无宏） | ZIP OPC | 是 | **v1 主目标** |
| `.docm` / `.dotm`（宏） | ZIP OPC + `word/vbaProject.bin`（CFB，[MS-OVBA](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/575462ba-bf67-4190-9fac-c275523c75fc)）；主文档内容类型改为 `application/vnd.ms-word.document.macroEnabled.main+xml` 或 `application/vnd.ms-word.template.macroEnabledTemplate.main+xml`，以 `vbaProject` 关系连接；项目还可关联 `word/vbaData.xml` | 是（宏启用主部件 + 宏部件） | v1 不生成宏；透传已有 vbaProject/vbaData |
| Flat OPC XML（Word “XML 文档”） | 单 XML 文件，根 `pkg:package`（Microsoft 扩展命名空间 `http://schemas.microsoft.com/office/2006/xmlPackage`） | 是（同一包模型的非 ZIP 序列化） | 可做导入/导出旁路 |
| 密码加密 .docx | **不是 ZIP**：外层 OLE CFB，内 `EncryptedPackage`/`EncryptionInfo`（[MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083)） | 内部仍是 OOXML 但不可直接 unzip | 需要专门加密模块 |
| 旧 `.doc` | CFB 二进制（Word Binary File Format，[MS-DOC](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)） | **否** | 不生成；读入需转换器 |
| RTF / Word 2003 XML（`w:document` 的 WordML 2003） | 非 OPC | **否** | 不生成 |
| PDF / HTML 导出 | Word 导出物 | 否 | 不由我们生成 |

> 因此“Word 完整功能” ⊃ “OOXML 可生成能力”：水印、TOC、修订、宏、IRM 等要么没有标准元素、要么依赖 Word 重算、要么是包外结构（详见第 11 节长尾）。

## 5. WordprocessingML 主体

### 5.1 部件与根元素

WordprocessingML 的每个 XML 部件有**固定的根元素**（Transitional `wml.xsd` 的 14 个全局元素，机械来源见第 12 节/附录 A）：

| 部件 | 根元素 | 内容类型后缀 | 说明 |
|---|---|---|---|
| `word/document.xml` | `w:document` | `wordprocessingml.document.main+xml` | 正文（唯一必选故事部件） |
| `word/glossary/document.xml` | `w:glossaryDocument` | `wordprocessingml.document.glossary+xml` | 构建基块库 |
| `word/headerN.xml` / `footerN.xml` | `w:hdr` / `w:ftr` | `wordprocessingml.header+xml` / `footer+xml` | 页眉/页脚故事 |
| `word/styles.xml` | `w:styles` | `wordprocessingml.styles+xml` | 样式定义 |
| `word/numbering.xml` | `w:numbering` | `wordprocessingml.numbering+xml` | 编号定义 |
| `word/settings.xml` | `w:settings` | `wordprocessingml.settings+xml` | 文档级设置 |
| `word/webSettings.xml` | `w:webSettings` | `wordprocessingml.webSettings+xml` | Web 视图设置 |
| `word/fontTable.xml` | `w:fonts` | `wordprocessingml.fontTable+xml` | 字体表 |
| `word/footnotes.xml` / `endnotes.xml` | `w:footnotes` / `w:endnotes` | `wordprocessingml.footnotes+xml` / `endnotes+xml` | 脚注/尾注故事 |
| `word/comments.xml` | `w:comments` | `wordprocessingml.comments+xml` | 传统批注故事 |
| 邮件合并收件人部件 | `w:recipients` | `wordprocessingml.mailMergeRecipientData+xml` | 收件人数据 |

> `w:txbxContent` 也是 w 命名空间的全局元素（文本框中可嵌入的段落流容器，见 6.2）。根元素上可出现 `w:conformance="strict"`（属性无前缀，[Strict/Transitional 均如此声明](https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip)）。

### 5.2 内容模型：document → body → 块级 → 内联

WordprocessingML 的内容层级（全部在 `w` 命名空间）：

```
w:document
 └─ w:body
     ├─ 块级元素序列：w:p | w:tbl | w:sdt | w:altChunk | w:customXml | w:bookmarkStart/End | …
     │    每个 w:p 可携带 w:pPr/w:sectPr（节尾段落）；body 末尾必须有一个 w:sectPr（末节）
     ├─ w:sectPr（末节属性）
     └─ w:body 尾部元素（w:pgSz 等已在 sectPr 内）

w:p (CT_P)
 ├─ w:pPr：w:pStyle/w:keepNext/w:keepLines/w:pageBreakBefore/w:framePr/w:widowControl/w:numPr
 │        /w:suppressLineNumbers/w:pBdr/w:shd/w:tabs/w:suppressAutoHyphens/w:kinsoku/w:wordWrap
 │        /w:overflowPunct/w:topLinePunct/w:autoSpaceDE/w:autoSpaceDN/w:bidi/w:adjustRightInd
 │        /w:snapToGrid/w:spacing/w:ind/w:contextualSpacing/w:mirrorIndents/w:suppressOverlap
 │        /w:jc/w:textDirection/w:textAlignment/w:textboxTightWrap/w:outlineLvl/w:divId
 │        /w:cnfStyle/w:rPr/w:sectPr
 └─ 内联内容（EG_PContent）：w:r | w:hyperlink | w:fldSimple | w:fldChar 组 | w:bookmarkStart/End
        | w:commentRangeStart/End | w:footnoteReference | w:endnoteReference | w:drawing | w:pict
        | w:object | w:sdt | w:customXml | m:oMath/m:oMathPara | w:smartTag | w:subDoc | w:dir

w:r (CT_R) ── w:rPr + 内容：w:t | w:br | w:tab | w:noBreakHyphen | w:softHyphen | w:sym | w:drawing | …
```

关键设计事实（直接影响 IR 建模）：

1. **顺序是 XSD 内容模型规定的**：`w:pPr` 必须在段落内容之前、`w:rPr` 在 run 内容之前、`w:tblPr`/`w:tblGrid` 在行之前等。**任何 IR 都不能用无序 map 表达父子关系**，必须保持有序序列（第 13.4 节）。
2. **属性都叫 `w:val` 等少量名字，语义靠“父元素 + 类型”**：如 `w:jc w:val="both"` 与 `w:ind w:val="…"`。解析/生成都需要 typed 值（枚举/整数/量纲）。
3. **单位制**：长度 twips（1/20 pt）、`w:sz` 是 half-points、DrawingML 用 EMU（914400/英寸）、`w:tblW w:type="pct"` 用 1/50 百分点；`w:spacing@w:line` 在 `lineRule="auto"` 时是 1/240 行，在 `exact`/`atLeast` 时是 twips。**IR 必须统一为类型化量纲，不能只存整数**。
4. **EG_* 组与 CT_* 类型**：词表用命名组（如 `EG_PContent`、`EG_RPrBase`、`EG_PPrBase`）与 `CT_*` 复杂类型组织；继承（如 `CT_RPr` 由 `EG_RPrBase` + 扩展）是机械可解析的（第 12.4 节）。
5. **run 级与段落级属性都有“样式来源”**：`rPr`/`pPr` 只写“直接格式”，其余继承自 `w:pStyle`/`w:rStyle`/`w:docDefaults`/主题/`w:styleId` 链。

### 5.3 样式、主题、编号、字体表

- **样式（`word/styles.xml`）**：`w:style`（`w:type`：`paragraph`/`character`/`table`/`numbering`）带 `w:styleId`（引用键）、`w:name`（内置样式名如 `Heading1`/`Normal`）、`w:basedOn`、`w:next`、`w:link`（段落↔字符联动）、`w:qFormat`、`w:uiPriority`、`w:semiHidden`、`w:unhideWhenUsed`、`w:rsid` 等；`w:docDefaults` 定义默认 pPr/rPr；`w:latentStyles` 定义“未显式列出但存在”的样式与默认行为。**Word 对内置样式有硬编码语义**（如 `Heading1` 参与 TOC、导航与大纲）——生成器必须保证内置样式名与 `styleId` 的约定。
- **主题（`word/theme/theme1.xml`，`a:theme`）**：`a:themeElements` 含 `a:clrScheme`（`a:dk1`/`lt1`/`dk2`/`lt2`、`a:accent1`…`a:accent6`、`a:hlink`/`folHlink` 色槽）、`a:fontScheme`（`a:majorFont`/`a:minorFont`，各含 `a:latin`/`a:ea`/`a:cs` 与 `a:font` 脚本映射）、`a:fmtScheme`（`a:fillStyleLst`/`a:lnStyleLst`/`a:effectStyleLst`/`a:bgFillStyleLst`）。run 属性用 `w:asciiTheme="majorHAnsi"` 等**主题引用**而非字体名（主题→字体表→真实字体名三层）。`w:settings/w:clrSchemeMapping` 映射主题槽到 20 个 w 颜色槽。
- **编号（`word/numbering.xml`）**：`w:abstractNum`（`w:nsid`、`w:multiLevelType`、9 级 `w:lvl`：`w:start`、`w:numFmt`（`decimal`/`lowerRoman`/`upperRoman`/`lowerLetter`/`upperLetter`/`ordinal`/`cardinalText`/`ordinalText`/`hex`/`chineseCounting`/`chineseLegalSimplified`/`bullet`/`none`…）、`w:lvlText`（`%1.` 占位）、`w:lvlJc`、`w:pPr`/`w:rPr`、`w:suff`、`w:isLgl`、`w:tentative`）+ `w:num`（`w:numId` → `w:abstractNumId`、`w:lvlOverride`）。段落用 `w:numPr/w:numId` + `w:ilvl` 引用。编号**延续/重启**语义是 Word 生态最经典的坑。
- **字体表（`word/fontTable.xml`）**：`w:font`（`w:name`）+ `w:panose1`/`w:charset`/`w:family`/`w:pitch`/`w:sig`/`w:altName`/`w:embedRegular` 等；run 用 `w:rFonts`（`w:ascii`/`w:hAnsi`/`w:eastAsia`/`w:cs` + 主题槽 + `w:hint`）四槽选择字体。

### 5.4 节、页眉页脚、页面设置

- **节（`w:sectPr`）**：每节末尾段落的 `w:pPr/w:sectPr` 定义该节；`w:body/w:sectPr` 是**最后一节**。内容：`w:pgSz`（`w:w`/`w:h`/`w:orient`）、`w:pgMar`（top/right/bottom/left/header/footer/gutter）、`w:pgNumType`（`w:start`/`w:fmt`/`w:chapStyle`）、`w:lnNumType`、`w:cols`、`w:formProt`、`w:docGrid`、`w:titlePg`、`w:headerReference`/`w:footerReference`（`w:type`：`default`/`first`/`even`，`r:id` 指向部件）、`w:footnotePr`/`w:endnotePr`、`w:pgBorders`、`w:rtlGutter`、`w:paperSrc` 等。`w:evenAndOddHeaders` 与 `w:mirrorMargins` 是 `w:settings` 的文档级开关，不是 `sectPr`/`pgMar` 的子元素。
- **页眉/页脚部件**是独立故事（自己的 `w:hdr`/`w:ftr` 根），可含完整段落流、表格、图片、`PAGE` 域。
- **版式差异**：分页、孤行控制（`w:widowControl`）、段前段后（`w:spacing`）、行距（`w:spacing w:line`/`w:lineRule`）最终由 Word 布局引擎按字体度量计算——**OOXML 描述意图，不描述像素**（第 1.3 节）。

### 5.5 域（Fields）——独立的小语言，不是 XML 标签

域是 Word 自动化机制的核心：**域代码（instruction）是一段类宏的小语言字符串，域结果（cached result）是生成时的静态文本**。OOXML 只提供“容器”，域代码的语法与语义由 Word 定义，官方字典见 [Word 域代码列表（Microsoft 支持，2026 版）](https://support.microsoft.com/en-us/office/list-of-field-codes-in-word-1ad6d91a-55a7-4a8d-b535-cf7888659a51)。

**两种容器**：

```xml
<!-- 简单域：w:fldSimple，一个元素包住缓存结果 -->
<w:fldSimple w:instr="PAGE"><w:r><w:t>3</w:t></w:r></w:fldSimple>

<!-- 复杂域：begin/separate/end 三个 fldChar 标记之间的内容 -->
<w:r><w:fldChar w:fldCharType="begin"/></w:r>
<w:r><w:instrText xml:space="preserve"> TOC \o "1-3" </w:instrText></w:r>
<w:r><w:fldChar w:fldCharType="separate"/></w:r>
<w:r><w:t>（缓存目录文本）</w:t></w:r>
<w:r><w:fldChar w:fldCharType="end"/></w:r>
```

要点（对 IR 的硬约束）：

1. **instruction 与 cached result 必须成对保存**；Word 按 `w:settings/w:updateFields`、用户执行 `F9`（常见为 `Ctrl+A` 后 `F9`）或打印时的更新策略决定是否重算并覆盖结果；`Alt+F9` 只切换域代码显示。**只写结果不写指令 = 静态文本；只写指令不写结果 = 更新前可能显示空白/错误**。
2. 域有 **dirty**（`w:dirty="true"`，提示需要重算）、**locked**（`w:fldLock`，禁止重算）属性；`w:fldData` 是 Transitional 专有的二进制专用数据槽（如旧 EQ 域）。
3. 域代码大小写不敏感，并以 `\开关` 携带参数与书签（`TOC \o "1-3" \h \z \u`）；复杂域通过独立的 `fldChar begin/separate/end` 序列嵌套，**不是把另一个域塞进 `w:instrText`**。这是一门需要独立 parser 的小语言，不能当普通 XML 处理。
4. 按用途归类（节选）：
   - **页码/编号**：`PAGE`、`NUMPAGES`、`SECTIONPAGES`、`SECTION`、`SEQ`（题注/图号）
   - **文档信息**：`TITLE`/`AUTHOR`/`FILENAME`/`FILESIZE`/`DOCPROPERTY`/`USERNAME`/`STYLEREF`/`DATE`/`TIME`/`PRINTDATE`/`SAVEDATE`/`NUMPAGES`
   - **引用**：`REF`、`PAGEREF`、`NOTEREF`（配合书签）
   - **目录/索引**：`TOC`、`TC`（标记目录项）、`XE`（索引项）、`INDEX`、`TOA`、`TA`、`RD`（引用文档）
   - **邮件合并**：`MERGEFIELD`、`MERGEREC`、`MERGESEQ`、`NEXT`、`NEXTIF`、`SKIPIF`、`IF`、`ASK`、`FILLIN`、`SET`、`DATABASE`、`INCLUDETEXT`、`INCLUDEPICTURE`
   - **逻辑/公式**：`IF`、`COMPARE`、`=Formula`、`QUOTE`、`ADVANCE`、`EQ`（方程域，**已弃用**，改用 OMML）
   - **自动化/链接**：`MACROBUTTON`、`HYPERLINK`、`LINK`（OLE 链接）、`DDE`、`INCLUDETEXT`、`INCLUDEPICTURE`、`IMPORT`、`AUTOTEXT`/`AUTOTEXTLIST`、`GLOSSARY`
   - **杂项/私有**：`PRIVATE`（第三方私有数据）、`PRINT`、`BARCODE`、`BIDIOUTLINE`（双向文字）

### 5.6 脚注、尾注、批注

- **脚注/尾注**：`word/footnotes.xml`/`endnotes.xml` 是独立故事，含特殊类型元素：`w:footnote w:type="separator"`（分隔符）、`continuationSeparator`、`continuationNotice`，正文用 `w:footnoteReference`/`w:endnoteReference`（`w:id`）引用；`w:footnotePr`/`w:endnotePr`（`w:pos`、`w:numFmt`、`w:numStart`、`w:numRestart`）可在节级覆盖。**分隔符/续注提示是容易漏的长尾**。
- **传统批注**：`word/comments.xml` 的 `w:comment`（`w:id`/`w:author`/`w:date`/`w:initials`）；正文用 `w:commentRangeStart`/`w:commentRangeEnd`（`w:id`）圈定范围 + `w:commentReference` 放置锚点。
- **现代批注（分版本扩展）**：主批注仍存 `comments.xml`；`commentsExtended.xml`（Word 2013+）以 `w15:commentEx@paraId` 对应批注末段，`paraIdParent` 表示回复，`done` 表示已解决；`people.xml` 保存作者；`commentsIds.xml`（Word 2016+）以 `w16cid:commentId@paraId/@durableId` 建立稳定 ID；`commentsExtensible.xml`（Word 2019+）以 `w16cex:commentExtensible@durableId/@dateUtc` 补充 UTC 时间与扩展列表。reactions（表情回应）另由 [MS-OREACTXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) 定义。**这些均为 Microsoft 扩展，且不能混用前缀/ID 作用域**（[MS-DOCX §2.1.2–2.1.5](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)）。

**当前 emitter 的配对约束**：同一个 typed comment handle 同时驱动 anchor start/end、reference 和 `comments.xml` entry，禁止在 XML 写出阶段分别分配 ID。`w:commentReference` 是 end marker 后的独立 run content；range boundary 同时是 run-merge barrier，避免相邻同格式文本合并后越过 anchor。该实现已覆盖确定性 package 生成与 OOXML schema 验证，但这不等于支持现代批注扩展。

### 5.7 修订与 rsid

- **跟踪修订**：`w:ins`/`w:del`（`w:author`/`w:date`/`w:id`）、`w:moveFrom`/`w:moveTo`（移动）、属性修订 `w:rPrChange`/`w:pPrChange`/`w:tblPrChange`/`w:tblGridChange`/`w:trPrChange`/`w:tcPrChange`/`w:sectPrChange`（change 元素保存**旧属性快照**，当前值仍在外层属性节点）、编号修订 `w:numberingChange`、表格修订 `w:cellIns`/`w:cellDel`/`w:cellMerge`；`w:settings/w:trackRevisions` 开启记录。修订的**嵌套、跨块范围与接受/拒绝语义**由 Word 专有算法处理，标准只定义表示。
- **rsid（修订会话 ID）**：`w:rsidR`/`w:rsidRPr`/`w:rsidDel`/`w:rsidP`/`w:rsidTr`/`w:rsidSect`/`w:rsidRDefault` 等十六进制会话标识，`w:settings/w:rsids`（`w:rsidRoot`、`w:rsid`）汇总。**生成器可省略（Word 会按需补写），但 round-trip 时需原样保留**。
- **冲突标记**：`w14:customXmlConflictInsRangeStart/End`、`w14:customXmlConflictDelRangeStart/End` 是 [MS-DOCX §2.6.1](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd) 定义的 Word 2010 扩展（协作冲突解决的修订）。

### 5.8 保护、邮件合并、内容控件、自定义 XML、书签

- **保护**：`w:settings/w:documentProtection` 用 `w:edit="readOnly|comments|trackedChanges|forms"`、`w:enforcement`，并共享两套密码属性组：现行 `w:algorithmName`/`w:hashValue`/`w:saltValue`/`w:spinCount`，Transitional 兼容 `w:cryptProviderType`/`w:cryptAlgorithmClass`/`w:cryptAlgorithmType`/`w:cryptAlgorithmSid`/`w:cryptSpinCount`/`w:hash`/`w:salt`；`w:writeProtection` 另有 `w:recommended` 并复用相同属性组。范围权限只由成对的 `w:permStart`/`w:permEnd` 表示：`w:id` 配对，start 上的 `w:ed`/`w:edGrp` 指定编辑者，另有表格列界与 `w:displacedByCustomXml`。**现行 schema 没有名为 `permissions` 的容器或名为 `password` 的属性；编辑保护不是加密**（加密见 4.6/10 节）。
- **邮件合并**：`w:settings/w:mailMerge`：`w:mainDocumentType`（`formLetters`/`mailingLabels`/`envelopes`/`catalog`…）、`w:dataType`（`textFile`/`database`/`spreadsheet`/`query`…）、`w:connectString`、`w:query`、`w:dataSource`（`r:id`）、`w:headerSource`、`w:destination`、`w:mailSubject`、`w:mailAsAttachment`、`w:viewMergedData`、`w:activeRecord`、`w:doNotSuppressBlankLines`、`w:addressFieldName` 等；收件人数据部件根 `w:recipients`（关系类型 `mailMergeRecipientData`）。合并字段在正文中是 `MERGEFIELD` 域。
- **内容控件（SDT）**：`w:sdt`/`w:sdtPr`/`w:sdtContent`/`w:sdtEndPr`；`w:sdtPr` 内有 `w:alias`、`w:tag`、`w:id`（`xsd:integer`，可为负）、`w:placeholder`（`w:docPart` 引用）、`w:dataBinding`（`w:xpath`/`w:storeItemID`/`w:prefixMappings`）、`w:lock`（`sdtContentLocked`/`sdtLocked`/`unlocked`），以及标准类型 `w:comboBox`/`w:dropDownList`/`w:date`/`w:docPartObj`/`w:picture`/`w:text` 等。复选框属于 Word 2010 扩展 `w14:checkbox`（内含 `w14:checked`/`checkedState`/`uncheckedState`），显示外观是 `w15:appearance`，重复节是 `w15:repeatingSection`/`repeatingSectionItem`。标准 `w:checkBox` 位于旧式 `w:ffData` 表单域，**不是 SDT 复选框**。控件可嵌套、可出现在块级或内联。
- **自定义 XML**：`customXml/itemN.xml`（任意 XML 数据）+ `customXml/itemPropsN.xml`（`ds:datastoreItem ds:itemID`，`ds` = `http://schemas.microsoft.com/office/2006/customXml`）；`w:dataBinding` 的 `w:storeItemID` 指向 itemID；正文中的 `w:customXml`/`w:customXmlPr` 包住“绑定范围”，配合 `w:customXmlInsRangeStart/End` 等做修订。schema：`shared-customXmlDataProperties.xsd`（`ds` 命名空间）。
- **书签与交叉引用**：`w:bookmarkStart`/`w:bookmarkEnd`（`w:id` 唯一、`w:name`）；`REF`/`PAGEREF` 域用书签名引用。Word 内部书签（`_TocNNN`、`_RefNNN`、`_GoBack`）由域/目录维护，生成器不要伪造。

### 5.9 对象、嵌入与 altChunk

- **OLE/ActiveX**：`w:object`（仅有 `w:dxaOrig`/`w:dyaOrig` 尺寸属性）可承载 VML Office 元素 `o:OLEObject`（`Type`/`ProgID`/`ShapeID`/`DrawAspect`/`ObjectID` 与 `r:id` → `word/embeddings/oleObjectN.bin`，CFB）或 WML 的 `w:control`（`w:name`/`w:shapeid`，ActiveX，`r:id` → `word/activeX/activeX1.bin` + `activeX1.xml`）；关系类型 `oleObject`/`control`。**二进制部件必须原样透传**（哈希保持）。
- **altChunk**：`w:altChunk`（`r:id` → 关系类型 `aFChunk`），目标部件内容类型如 `text/html`/`text/plain`/`application/xhtml+xml`；Word 打开时转换导入。**生成 HTML 时不用它——它是“导入位”，不是输出位**。
- **子文档**：`w:subDoc`（`r:id` → `subDocument` 关系）引用外部/内部子文档部件；主从文档长尾。
- **文档变量**：`w:settings/w:docVars`/`w:docVar`（`w:name`/`w:val`），被 `DOCVARIABLE` 域引用。

## 6. 绘图：DrawingML / VML / 图表 / SmartArt / 公式

### 6.1 DrawingML 主模型（`a` 命名空间）

DrawingML（`http://schemas.openxmlformats.org/drawingml/2006/main`，本机械统计 321 个元素名/215 个属性名）是“矢量图形对象模型”：

- DrawingML main 定义 `a:sp`/`a:grpSp`/`a:pic`/`a:graphicFrame`/`a:cxnSp` 等形状节点，但**形状树容器由宿主词表决定**：PowerPoint 用 `p:spTree`，现代 Word 用 `wps`/`wpg`，锁定画布用 `lc:lockedCanvas`；`a` 命名空间没有通用的 `spTree`。每个 `a:sp` 有 `a:spPr`（`a:xfrm`（`a:off`/`a:ext`）、`a:prstGeom` 或 `a:custGeom`、`a:solidFill`/`a:gradFill`/`a:blipFill`/`a:pattFill`/`a:grpFill`/`a:noFill`、`a:ln`、`a:effectLst`）和 `a:txBody`（`a:bodyPr`、`a:lstStyle`、`a:p` > `a:r` > `a:rPr`/`a:t`）。
- 文本模型是**另一套 mini-Word**：`a:pPr`/`a:rPr` 有自己的一套属性（`a:lnSpc`、`a:spcBef`、`a:buChar`…），与 w:rPr 不通用。
- 全局扩展点：`a:extLst`/`a:ext`（`uri` 属性）——Microsoft 扩展的主要挂载点之一。
- 全局元素（8 个）：`a:graphic`、`a:blip`、`a:theme`、`a:themeOverride`、`a:themeManager`、`a:tbl`、`a:tblStyleLst`、`a:videoFile`。

### 6.2 在 Word 中的承载：inline/anchor 与 wps/wpg

- **锚定**：`w:drawing` 内是 `wp:inline`（随文）或 `wp:anchor`（浮动）。浮动结构含 `wp:simplePos`、`wp:positionH`/`wp:positionV`（各自以未加前缀的 `relativeFrom` 属性选页面/页边距/栏/段落坐标系，子元素为 `wp:align` 或 `wp:posOffset`）、`wp:wrapSquare`/`wp:wrapTight`/`wp:wrapThrough`/`wp:wrapTopAndBottom`/`wp:wrapNone`（可带 `wp:wrapPolygon`）、`wp:docPr` 与 `wp:cNvGraphicFramePr`；`behindDoc`、`distT/B/L/R`、`allowOverlap` 等是 `wp:anchor` 的未加前缀属性。`wp:docPr` 的 `id`/`name`/`descr`/`title` 也都是未加前缀属性。**元素 QName 与属性 QName 不可混写；浮动坐标系是布局长尾**。
- `a:graphic > a:graphicData` 按 `uri` 选择负载：picture URI 内是 `pic:pic`，chart URI 内是 `c:chart`，diagram URI 内是 `dgm:relIds`；新型图表 ChartEx 则使用 Microsoft 扩展 URI 与 `cx:chart` 引用。
- **现代 Word 形状**使用 Word 扩展：`wps:wsp`（`WordprocessingShape` 命名空间 `http://schemas.microsoft.com/office/word/2010/wordprocessingShape`，内含 `wps:cNvSpPr`/`wps:spPr`/`wps:txbx`（> `w:txbxContent`，文本框故事）/`wps:bodyPr`）、`wpg:wgp`（组）、`wpc:wpc`（画布）及 `wpi:*`（Ink）；效果扩展在 `w14:`（2010）、`a14:`（DrawingML 2010）等命名空间。旧式 Word 形状通常是 VML `w:pict/v:shape`，不是直接嵌入 `a:sp`。

### 6.3 VML（Transitional 专属，历史兼容）

- VML 是 2007 之前的 Word 绘图语言，位于 `urn:schemas-microsoft-com:vml`（`v:`）、`urn:schemas-microsoft-com:office:office`（`o:`）、`urn:schemas-microsoft-com:office:word`（`w10:`）三个命名空间，**只存在于 Transitional schema**（[ECMA-376 Part 4](https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip)，5 个 vml-*.xsd）。
- 典型承载：`w:pict`（w 命名空间，Transitional 才有）内 `v:shape`/`v:group`/`v:rect`/`v:oval`/`v:line`/`v:polyline`/`v:image`/`v:shapetype` + `v:path`/`v:fill`/`v:stroke`/`v:textbox` + `o:OLEObject`/`o:LinkType` + `w10:wrap`。**水印、旧文本框、批注框、2007 版兼容对象都用它**。
- 统计：`vml-main.xsd` 23 个元素名/106 个属性名；`vml-officeDrawing.xsd` 32/181（大量 Office/VML 专用属性）；`vml-wordprocessingDrawing.xsd`（`w10`）6/6。
- 生成器策略：**v1 不生成 VML；读入/round-trip 时原样保留**（w:pict 内的 v: 内容按 opaque 处理）。

### 6.4 图表（`c`、`c15`、`cx`）

- 经典图表部件 `word/charts/chartN.xml`（`c:chartSpace`，221 个元素名/25 个属性名）包含 `c:chart`、`c:plotArea`、各类 `c:*Chart`、`c:ser`、轴、图例、标题与样式。系列既可直接缓存数据，也可用 `c:numRef`/`c:strRef` 引用工作簿范围并保存 `c:numCache`/`c:strCache`；可选 `c:externalData@r:id` 指向内嵌 xlsx（关系类型 `package`）。**图表 XML 不是“只有视图”——结构、样式、公式引用和缓存都需与可选工作簿保持一致**。
- Microsoft 对经典模型另有 `c15`/`c16` 扩展；现代 treemap、sunburst、box-and-whisker、waterfall、funnel、histogram、Pareto、region map 等主要由独立 ChartEx 部件承载：内容类型 `application/vnd.ms-office.chartex+xml`、关系 `http://schemas.microsoft.com/office/2014/relationships/chartEx`、根 `cx:chartSpace`（`http://schemas.microsoft.com/office/drawing/2014/chartex`）。两套模型不可当作同一个 `c:chart` 子类型（[MS-ODRAWXML ChartEx](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/5d0d453e-adac-43be-a797-59b9916593dd)）。

### 6.5 SmartArt（`dgm`）

- 文档的 `a:graphicData` 内以 `dgm:relIds`（`r:dm`/`r:lo`/`r:qs`/`r:cs`）引用 data/layout/quickStyle/colors；`word/diagrams/dataN.xml` 根是 `dgm:dataModel`，其中 `dgm:pt` 表示节点、`dgm:cxn` 表示连接。配套还有 `layoutN.xml`/`quickStyleN.xml`/`colorsN.xml`/`drawingN.xml`（diagramDrawing）。`dml-diagram.xsd` 的 65 个元素名/77 个属性名是整个 `dgm` schema 统计；其全局根之一是 `dgm:dataModel`，没有名为 `diagram` 的根元素。
- **布局算法（摆放节点、连线、动画）在 Word 内实现**——OOXML 只描述数据与选择，不描述几何。dgm14（`http://schemas.microsoft.com/office/drawing/2010/diagram`）与 dsp（`.../drawing/2008/diagram`）是扩展。

### 6.6 公式（OMML，`m` 命名空间）

- `m:oMath`（行内）/`m:oMathPara`（独立段）；124 个元素名。结构：`m:sSup`/`m:sSub`/`m:sSubSup`/`m:rad`/`m:nary`/`m:f`（分式）/`m:d`（分隔符）/`m:func`/`m:limLow`/`m:limUpp`/`m:groupChr`/`m:bar`/`m:eqArr`/`m:m`（矩阵）/`m:acc`；`m:r` > `m:rPr`/`m:t`（文本）；属性用 `m:val`（`m:sty`、`m:pos`、`m:brkBin`…）。
- 线性格式（Linear Format，如 `a/b`、`a_b^c`）与 OMML 双向转换是 Word 生态独立能力；`w:settings/m:mathPr`（`m:mathFont`、`m:brkBin`、`m:intLim`、`m:naryLim`、`m:smallFrac`、`m:dispDef`、`m:lMargin`/`m:rMargin`、`m:defJc`、`m:wrapIndent`）配置公式默认。
- **EQ 域已废弃**，新公式一律 OMML。公式转换（LaTeX ↔ OMML）质量是保真高风险区。

## 7. Markup Compatibility 与 Microsoft 扩展命名空间

### 7.1 MC 词汇（ECMA-376 Part 3 = ISO/IEC 29500-3）

Markup Compatibility 命名空间：`http://schemas.openxmlformats.org/markup-compatibility/2006`（前缀 `mc`）。经我们对 [Part 3（5th，2015-12）](https://ecma-international.org/wp-content/uploads/ECMA-376-3_5th_edition_december_2015.zip) 全文核对，MC 词汇**只有**：

- 元素：`mc:AlternateContent`、`mc:Choice`、`mc:Fallback`（§7.5–7.7）；
- 属性：`mc:Ignorable`（§7.2，空格分隔的前缀列表，声明“可忽略命名空间”）、`mc:ProcessContent`（§7.3，`前缀:本地名|*`，声明“忽略但保留其内容”）、`mc:MustUnderstand`（§7.4，必须理解的命名空间）、`mc:Requires`（`Choice` 上的能力声明）。
- **注意**：部分旧资料提到的 `mc:PreserveElements`/`mc:PreserveAttributes` **不在现行 Part 3 中**（本版标准无此两属性）；MCE 的规范定义以内嵌 RELAX NG/NVDL 形式给出（Part 3 附录 B），处理流程分三步：先处理 Ignorable/ProcessContent，再选 AlternateContent 的 Choice/Fallback，最后处理 MustUnderstand 并输出（§9.2–9.4）。
- **语义**：`mc:AlternateContent` 让“不懂新词表的阅读器”退回 `mc:Fallback`，懂的阅读器选带 `Requires` 匹配的第一个 `mc:Choice`。Word 是典型消费者：文档里 `w14:`/`w15:`/`a16:` 等扩展几乎总是配 `mc:Ignorable="w14 w15 …"` 声明在根元素上。

[MS-DOCX §2.2](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd) 的硬规则：**Word 扩展要么用 `mc:Ignorable`、要么用 `mc:AlternateContent`、要么挂在 `extLst` 上**，否则不能保证兼容——这条规则也是生成器的合规红线（见 13.6）。

### 7.2 Microsoft 扩展命名空间总表

Microsoft 扩展由 [MS-DOCX](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)（w 系）、[MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de)（DrawingML 系）、[MS-OEXTXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)（共享）等规范定义。**按年份给出 Word 官方 schema 附录中的扩展闭包**（统计口径：局部+全局声明名去重，来源 [MS-DOCX Appendix A 的 10 个 Full XML Schema 页面](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/d0a2e301-0ff7-4e9e-9bb7-ff47070dce0a)）：

| 命名空间 URI（`http://schemas.microsoft.com/office/…`） | 前缀 | 年份 | 元素名 | 属性名 | 用途示例 |
|---|---|---|---|---|---|
| `word/2010/wordml` | `w14` | 2010 | 32 | 14 | `w14:paraId`/`w14:textId`（协作合并）、`w14:checked`、`w14:rPr` 扩展（`glow`/`shadow`/`reflection`/`textOutline`/`textFill`/`scene3d`/`props3d`/`ligatures`/`numForm`/`numSpacing`/`stylisticSets`/`cntxtAlts`，[MS-DOCX §2.2.1](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)）、`w14:discardImageEditingData` 等 |
| `word/2012/wordml` | `w15` | 2012 | 18 | 8 | `w15:docId`、`w15:chartTrackingRefBased`、`w15:commentEx`/`commentsEx`（commentsExtended）、`w15:person`/`people`、`w15:footnoteColumns` 等 |
| `word/2015/wordml/symex` | `w16se` | 2015 | 1 | 2 | 符号替换扩展 |
| `word/2016/wordml/cid` | `w16cid` | 2016 | 2 | 2 | `w16cid:commentsIds`/`commentId`：`paraId` 到 `durableId` 的批注 ID 映射 |
| `word/2018/wordml` | `w16` | 2018 | 1 | 1 | `w16:ext`/`uri`：commentsExtensible 等结构内的开放扩展项 |
| `word/2018/wordml/cex` | `w16cex` | 2018 | 3 | 3 | `commentsExtensible`/`commentExtensible` 与 `durableId`/`dateUtc`/`intelligentPlaceholder` |
| `word/2020/wordml/sdtdatahash` | `w16sdtdh` | 2020 | 0 | 1 | SDT 数据哈希 |
| `word/2023/wordml/word16du` | `w16du` | 2023 | 0 | 1 | UTC 日期属性扩展 `w16du:dateUtc` |
| `word/2024/wordml/sdtformatlock` | `w16sdtfl` | 2024 | 0 | 1 | SDT 格式锁定 |
| `word/2026/wordml/cei` | `w16cei` | 2026 | 2 | 1 | 批注实体信息（`commentEntityInfo`/`extLst`） |
| **合计**（未跨命名空间去重） | | | **59** | **34** | |

DrawingML 扩展命名空间（[MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de) 附录 schema 覆盖）：

| 命名空间 URI（`http://schemas.microsoft.com/office/…`） | 前缀 | 用途 |
|---|---|---|
| `drawing/2010/main` | `a14` | 2010 效果扩展（阴影预设、`a14:imgProps` 等） |
| `drawing/2012/main` | `a15` | 2012 图形扩展 |
| `drawing/2013/main`、`drawing/2013/main/command` | `a16`?/`ac` | 2013 图形与命令扩展 |
| `drawing/2014/main` | `a16` | 2014 图形扩展 |
| `drawing/2016/11/main` | `a1611` | 2016 图形扩展 |
| `drawing/2007/8/2/chart` | `c14` | 2008 图表扩展 |
| `drawing/2010/chartDrawing` | `cdr14` | 图表绘图扩展 |
| `drawing/2012/chart`、`drawing/2014/chart` | `c15`/`c16` | 经典 `c:chart` 模型的版本化扩展 |
| `drawing/2012/chartStyle` | `cs15` | 图表样式扩展 |
| `drawing/2014/chartex` | `cx` | 新图表引擎 |
| `drawing/2010/diagram`、`drawing/2008/diagram` | `dgm14`/`dsp` | SmartArt 扩展 |
| `drawing/2016/SVG` | `asvg` | SVG 图片 |
| `drawing/2016/ink` | `aink` | Ink 墨迹 |
| `drawing/2017/decorative` | `adec` | 装饰性标记（无障碍） |
| `drawing/2017/model3d`、`drawing/2018/animation`、`drawing/2018/animation/model3d` | `am3d`/`aanim`/`a3danim` | 3D 模型与动画 |
| `drawing/2018/hyperlinkcolor`、`drawing/2018/sketchyshapes` | — | 链接色、草图形状 |
| `drawing/2020/classificationShape`、`drawing/2021/livefeed`、`drawing/2021/scriptlink`、`drawing/2022/imageformula` | — | 分类形状、动态源、脚本链接、图像公式 |
| `word/2010/wordprocessingShape`、`word/2010/wordprocessingGroup`、`word/2010/wordprocessingCanvas`、`word/2010/wordprocessingInk`、`word/2010/wordprocessingDrawing` | `wps`/`wpg`/`wpc`/`wpi`/`wp14` | Word 2010+ 形状体系 |
| `word/2012/wordprocessingDrawing` | `wps12` | 2012 形状扩展 |
| `word/2020/oembed` | — | oEmbed 嵌入 |
| `word/2006/wordml` | `wne` | Word 2006 扩展（跨文档引用） |
| `powerpoint/2010/main`、`powerpoint/2014/inkAction` | `p14`/`iact` | 演示扩展（Word 中主要出现在嵌入对象场景） |

其他常用 Microsoft 命名空间：`http://schemas.microsoft.com/office/2006/customXml`（`ds`，customXml itemProps）、`http://schemas.microsoft.com/office/2006/xmlPackage`（`pkg`，Flat OPC）、`http://schemas.microsoft.com/office/word/2012/wordml` 之上还有 [MS-OEXTXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)（`office/2019/extlst` 共享 extLst）与 [MS-OWEXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)（Web 扩展部件）等。

> **结论**：仅 ECMA-376 + MS-DOCX 的统计 **不等于** Word 实际完整集合——还必须并入 MS-ODRAWXML（DrawingML 扩展）、MS-OEXTXML、MS-OWEXML 等（第 12.6 节给出“规范并集”边界）。Word 是开放扩展世界，**不存在单一有限标签全集**。

## 8. Strict 与 Transitional

### 8.1 定义与来源

- **Transitional**：ECMA-376 Part 4 / ISO/IEC 29500-4，词表 URI 为 `http://schemas.openxmlformats.org/…`。目的是“忠实表示 2007 之前 Office 文档语料”，因此包含 VML、一批 legacy 兼容元素与 `w:compat` 开关。**Word 默认写出的就是 Transitional**。
- **Strict**：ECMA-376 Part 1 / ISO/IEC 29500-1，词表 URI 为 `http://purl.oclc.org/ooxml/…`（如 `http://purl.oclc.org/ooxml/wordprocessingml/main`），根元素带 `w:conformance="strict"`。目的是“干净、可扩展的词表”（VML 移除、legacy 元素移除、扩展点统一为 `extLst`/MC）。
- 两份 XSD 均在我们解析的官方 zip 中：Part 1 的 Strict 21 个 XSD、Part 4 的 Transitional 26 个 XSD（多出的 5 个是 VML）。

### 8.2 机械差异（本次实测）

| 维度 | Strict | Transitional |
|---|---|---|
| w 命名空间 URI | `http://purl.oclc.org/ooxml/wordprocessingml/main` | `http://schemas.openxmlformats.org/wordprocessingml/2006/main` |
| wml.xsd 元素名/属性名 | 546 / 256 | 613 / 274 |
| wml.xsd 全局元素（部件根） | 13（无 `txbxContent`） | 14（含 `txbxContent`） |
| VML（v/o/w10 等 5 个 XSD） | 无 | 有 |
| `w:pict` | 无（Strict 词表中不存在） | 有 |
| Transitional-only w 元素 | — | **67 个**（如 `alignTablesRowByRow`、`autoSpaceLikeWord95`、`doNotUseHTMLParagraphAutoSpacing`、`fldData`、`hMerge`、`legacy`、`mwSmallCaps`、`noTabHangInd`、`doNotVertAlignInTxbx`、`footnoteLayoutLikeWW8` 等 legacy 兼容元素；完整清单见附录 B 的差异说明与[第 12.5 节](#12-完整标签属性边界可审计闭包)） |
| 全套 bundle 元素名/属性名 | 21 XSD：2,133 / 1,744 | 26 XSD：2,338 / 2,088 |
| 全局元素/全局属性 | 124 / 14 | 174 / 67 |

### 8.3 Word 行为与生成器结论

- [MS-OI29500 §2.1.37](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/)：Word 2007 **忽略** `conformance` 属性；Word 2010 也忽略（除非安装 OOXML Strict Converter for Office 2010）。
- Word 2013+ 可打开/保存 Strict 文档（Strict Open XML Document），但默认保存仍为 Transitional；Strict 词表**不含 VML 与 67 个 legacy w 元素**，因此“把任意 Transitional 文档转 Strict”不可能无损。
- **生成器结论：v1 只产出 Transitional（`schemas.openxmlformats.org` + `conformance="transitional"`）**。Strict 保留为未来选项：同一 IR 的 Emitter 参数化（命名空间表 + 词表过滤）是可行的，但需要额外的 Strict 验证管线与“legacy 功能降级”映射（如 `w:pict` → `w:drawing` 转换）。

## 9. 国际化：复杂脚本、双向文字、CJK、字体

### 9.1 文本编码与空白

- OOXML 是 XML 1.0：文本为 Unicode（UTF-8/UTF-16 均可，Word 写 UTF-8）；`w:t` 内空白默认折叠，**保留空白必须 `xml:space="preserve"`**（如尾随空格、`w:instrText`）。
- 字符引用：`_x0000_` 转义约定用于非法 XML 字符的迁移（Word 用 `_xHHHH_` 表示不能直接书写的码位）；代理对、组合字符按 Unicode 处理。

### 9.2 语言与字体选择（四槽模型）

- `w:rPr/w:lang`：`w:val`（Latin/高 ANSI 语言）、`w:eastAsia`（东亚语言）、`w:bidi`（复杂脚本语言）；`w:settings/w:themeFontLang` 设默认三槽语言。
- `w:rPr/w:rFonts` 是**四个并行的字体槽**：`w:ascii`、`w:hAnsi`、`w:eastAsia`、`w:cs`（complex script），另有主题槽 `w:asciiTheme`/`w:hAnsiTheme`/`w:eastAsiaTheme`/`w:cstheme`（值 `majorHAnsi`/`minorHAnsi`/`majorEastAsia`/`minorEastAsia`/`majorBidi`/`minorBidi`）与 `w:hint`（`eastAsia`/`cs`，消歧提示）。**同一个 run 可以四种脚本四种字体**。
- 主题 `a:fontScheme` 里 `a:majorFont`/`a:minorFont` 各含 `a:latin`/`a:ea`/`a:cs` 与按脚本的 `a:font script="…"` 映射（第 5.3 节）——“主题字体 → 字体表 → 真实字体”三层解析。

### 9.3 复杂脚本与双向文字（RTL）

- **复杂脚本专属 run 属性**：`w:rPr` 有独立的 `w:bCs`（粗体-复杂脚本）、`w:iCs`（斜体-复杂脚本）、`w:szCs`（字号-复杂脚本）以及 `w:cs`（“此 run 为复杂脚本”开关，配合 `w:lang w:bidi`）。**生成器必须区分常规与 CS 属性槽**。
- **双向文字**：段落级 `w:bidi`（`w:val="true"` 段落从右向左排）、run 级 `w:rtl`；块级包裹 `w:dir`（`CT_DirContentRun`，值 `ltr`/`rtl`）与 `w:bdo`（`CT_BdoContentRun`，显式覆盖 [UAX #9](https://www.unicode.org/reports/tr9/) 解析方向）；表格/节级 `w:bidiVisual`（表格行从右排）；节级 `w:rtlGutter`。缩进/对齐用 `w:start`/`w:end`（逻辑）而不是 `w:left`/`w:right`（物理）时，RTL 自动镜像（`w:mirrorIndents`、`w:mirrorMargins`）。
- 显示顺序（visual order）由 Word 按 [UAX #9](https://www.unicode.org/reports/tr9/) 计算；**OOXML 只存逻辑顺序**——这是 IR 必须遵守的铁律（禁止把显示顺序写回文件）。

### 9.4 CJK 排版

- **拼音/注音（ruby）**：`w:ruby` 由 `w:rubyPr`、`w:rt`（注音文本，内含 `w:r`）与 `w:rubyBase`（基准文本，内含 `w:r`）组成；属性含 `w:rubyAlign`（`center`/`distributeLetter`/`distributeSpace`/`left`/`right`/`rightVertical`）、`w:hps`（注音字号，half-points）、`w:hpsRaise`、`w:hpsBaseText`。schema 中没有单独的 `rubyText` 元素。
- **字符网格**：节级 `w:docGrid`（`w:type`：`lines`/`linesAndChars`/`snapToChars`/`default`；`w:linePitch` 是 twips 行距，另有 `w:charSpace`）；配合 `w:snapToGrid`（段/run）控制贴格。
- **断行与标点压缩**：段落级 `w:kinsoku`（避头尾）、`w:wordWrap`、`w:overflowPunct`（标点悬挂）、`w:topLinePunct`（行首标点）、`w:autoSpaceDE`/`w:autoSpaceDN`（中日韩与拉丁/数字间自动留白）、`w:adjustRightInd`；文档级兼容开关 `w:strictFirstAndLastChars`（严格避头尾规则）、`w:noLineBreaksAfter`/`w:noLineBreaksBefore` 等（这些开关语义见 [MS-OI29500 §2.1.420](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/) 与 MS-DOCX）。断行基础算法遵循 [UAX #14](https://www.unicode.org/reports/tr14/)，宽度属性遵循 [UAX #11](https://www.unicode.org/reports/tr11/)。
- **竖排**：`w:textDirection`（`tbRl`/`btLr`/`lrTb` 等，段/单元格）；竖排时的字符方向按 [UAX #50](https://www.unicode.org/reports/tr50/)（垂直定向）。

### 9.5 字体回退、整形与跨环境确定性

- **回退链**：`w:rFonts` 指定字体 → `fontTable.xml`（`w:font` 的 `w:panose1`/`w:family`/`w:pitch`/`w:sig` 是回退线索）→ 主题 → Word 的字体替代表（Word 内部逻辑，非标准）。**同一文档在不同机器上可能用不同字体渲染**。
- **整形（shaping）**：阿拉伯/印度系/泰文等复杂脚本的字形形成由 Word 排版器（Windows 上的 Uniscribe/DirectWrite 之上）按 [OpenType 规范](https://learn.microsoft.com/en-us/typography/opentype/spec/) 与[特性列表](https://learn.microsoft.com/en-us/typography/opentype/spec/featurelist)完成；特性开启（`liga`/`kern`/`clig`…）部分可由 Word 2010 扩展 `w14:ligatures` 与标准 `w:kern` 控制，但**最终字形不可由 OOXML 精确指定**。
- **跨环境确定性结论（IR 硬约束）**：断行、分页、字体度量、域结果显示、编号渲染、ruby 尺寸，均受 **Word 版本、系统 locale、已装字体、打印驱动**影响。**IR 不得承诺“像素级跨环境确定”**；IR 只能承诺“语义/结构确定”，布局保真以 Word（一个明确的版本+语言+字体环境）为基准验收。

## 10. 安全、隐私、数字签名

### 10.1 三层安全语义必须分开

| 层 | 机制 | 载体 | 效果 |
|---|---|---|---|
| 编辑保护 | `w:settings/w:documentProtection`、`w:writeProtection` | OOXML（w 命名空间） | 阻止编辑/表单修改（哈希校验，Word 打开时可提示）；**不加密、不保密** |
| 范围权限 | 成对的 `w:permStart`/`w:permEnd`（`w:id`、`w:ed`/`w:edGrp`） | OOXML | 限制任意内容范围或表格列的可编辑者 |
| 机密性加密 | OLE CFB 外壳 + `EncryptedPackage`/`EncryptionInfo`（agile 加密，AES；旧式 standard 加密） | [MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083) | **文件不再是可 unzip 的 OPC**；打开需口令 |
| IRM | 权限服务 + 文档内权限数据 | [MS-OFFCRYPTO](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083) | 服务端控制访问/水印/期限 |

> **不要把 `documentProtection` 说成“加密”**：它只是可被绕过的编辑限制（哈希在文件内可见）；真正的密码加密是包外结构（第 4.6 节）。

### 10.2 攻击面清单（生成器必须aware）

- **OPC 数字签名**：签名部件 `_xmlsignatures/*`；**任何重打包都会使签名失效**，round-trip 时必须显式报告；签名只覆盖被引用的部件/关系（Part 2 语义），未覆盖部件可被替换——验证时必须重新计算覆盖集（[ECMA-376 Part 2](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip)）。
- **外部关系**：`TargetMode="External"` 的目标（超链接、外部数据源、外部子文档）不在包内，Word 打开时按其 Target 访问——**生成器不得跟随/解析外部目标**；对 `attachedTemplate`（模板链）、`w:subDoc`（外部子文档）同样。
- **altChunk**：`w:altChunk` 的 HTML/文本由 Word 导入解析——HTML 解析面（脚本剥离、CSS 导入、远程资源）属于 Word 侧风险，生成器应避免写入不可信 HTML。
- **XSLT**：`w:settings` 遗留的 `w:saveThroughXslt`/`w:useXSLTWhenSaving` 会在保存时执行转换——**绝不读取/写入来自不可信来源的 XSLT 引用**。
- **OLE/ActiveX**：`word/embeddings/*`、`word/activeX/*` 是激活执行面（OLE 激活、宏执行）；`vbaProject.bin`（[MS-OVBA](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/575462ba-bf67-4190-9fac-c275523c75fc)）是宏执行面。**生成器只透传字节，不做任何解释**；内嵌包激活规则见 [MS-OI29500](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/)（按 CLSID 决定激活器）。
- **ZIP 与 XML 面**：拒绝 zip bomb/超深嵌套/DTD 与外部实体；部件名路径穿越防护；`[Content_Types].xml` 歧义拒绝。

### 10.3 隐私泄露面

- **文档属性**：`docProps/core.xml`（`dc:creator`、`cp:lastModifiedBy`、`dc:title`…）、`docProps/app.xml`（`ep:Company`、`ep:Manager`、`ep:TotalTime`、`ep:HeadingPairs`…）、`docProps/custom.xml`（任意名值对）。
- **作者痕迹**：批注 `w:comment/@w:author`/`w:initials`、修订 `w:ins/@w:author`、`word/people.xml`（联系人邮箱/头像 URL）、`w15:docId`（文档唯一 ID，跨文档指纹）、`rsid`（同一作者编辑的文档间指纹关联）。
- **其他**：`w:settings/w:savePreviewPicture` → `docProps/thumbnail.*`（预览可能含版面内容）、`word/printerSettings/*.bin`（可能含打印机名/路径）、嵌入式字体、超链接 URL，以及 `o:OLEObject@Type="Link"` 对应的外部关系目标等文件路径。
- **清除机制**：`w:settings/w:removePersonalInformation`（保存时移除作者/时间）、Inspector 功能；**生成器应提供“隐私清洗”开关**（清 core props 作者、去掉 rsid/people/docId、剥离 printerSettings）。

## 11. 边界与长尾清单

### 11.1 三类能力边界（先定性，再列项）

| 类别 | 含义 | 典型 | 生成器动作 |
|---|---|---|---|
| ① OOXML 持久化语义 | 功能落在文件里，可直接生成 | 文本、样式、表格、节、图片、SDT、customXml、批注 | **生成** |
| ② Word 操作 | 操作产生/更新 OOXML，但操作本身不在文件里 | 分页/重排、域更新、TOC 重建、比较合并、邮件合并执行、拼写语法、导出 PDF、打印 | **埋种子**（`w:updateFields`、域指令），结果由 Word 算 |
| ③ 云/应用服务 | 不在任何文件格式内 | 共同创作会话、AutoSave/版本历史、Copilot/Editor/Dictation/Translate | **不涉及** |

> 功能矩阵（第 3 节）的“保真风险”列已按此定性；“Word 完整功能”⊃“OOXML 可生成能力”正是因为 ②③ 类。

### 11.2 长尾清单（按是否影响 DSL/IR 分组）

**A 组：影响 IR 建模，必须设计进数据模型（按优先级）**

| 长尾项 | 关键事实 | 对 DSL/IR 的影响 |
|---|---|---|
| 域代码 | 独立小语言；instruction 与 cached result 成对；`fldSimple` vs `fldChar begin/separate/end`；`w:dirty`/`w:fldLock`/`updateFields`（[5.5 节](#55-域fields独立的小语言不是-xml-标签)） | IR 需 Field 节点（{kind, instruction, cachedResult, dirty, locked}）；不要试图“解释”域语义 |
| 复杂脚本与双向文字 | 逻辑顺序存储；`w:bidi`/`w:rtl`/`w:dir`/`w:bdo`/`bCs`/`iCs`/`szCs`/`w:lang@bidi` | IR 文本必须保序；方向是属性不是重排结果；bidi 是渲染层 |
| ruby/拼音 | `w:ruby` 三件套；ruby 文本与基准文本分离 | IR 需要 Ruby 结构（基准+注音+对齐参数） |
| East Asian 版式 | `w:docGrid`/`w:snapToGrid`/`w:kinsoku`/`w:overflowPunct`/`w:topLinePunct`/兼容开关 | 属性透传；断行是渲染层 |
| 兼容设置 | `w:compat`/`w:compatSetting`（name/uri/val 的开放字典，语义在 [MS-DOCX §2.3](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)） | IR 用“键值对袋”透传；禁止枚举语义 |
| 内容控件 SDT | `w:sdt` 可嵌套、块级/内联；与 customXml 绑定 | IR 需要 SDT 节点与绑定元数据 |
| 自定义 XML 与范围 | `customXml/*` 部件 + `w:customXml*Range*` + `w:dataBinding` | IR 需要“数据存储 + 范围引用”两个维度 |
| 批注体系 | 传统批注 + 现代批注四部件 + reactions | IR 需要 Comment（含范围）+ 线程 ID + 作者引用 |
| 修订与 rsid | `w:ins/del/move*/*Change` 嵌套；rsid 会话 | IR 需要“修订覆盖层”（属性 vs 内容 vs 表格）；rsid 可丢但 round-trip 需保留 |
| 书签/交叉引用/目录 | `w:bookmarkStart/End`；`REF`/`PAGEREF`/`TOC`；`w:updateFields` | IR 需要命名书签池 + 引用域；目录结果不可由生成器计算 |
| 脚注/尾注及分隔符 | `w:footnote`/`endnote` + `separator`/`continuationSeparator`/`continuationNotice` | IR 需要“注释故事 + 特殊分隔符条目”；分隔符常被遗漏 |
| 文本框故事 | `wps:txbx` > `w:txbxContent`（或 VML `v:textbox`）内的完整段落流 | IR 需要“story”概念：正文/页眉页脚/脚注尾注/文本框/批注框是并列的故事 |
| 形状锚定 | `wp:anchor` 坐标系（相对页面/边距/栏/段落 + 环绕） | IR 需要“浮动对象 + 锚点 + 环绕多边形” |
| 主题/字体回退 | 主题槽 → 字体表 → 真实字体三层；`w:asciiTheme` 等 | IR 需要“字体规格（四槽+主题槽+hint）”而不是单一字体名 |
| 邮件合并 | `w:mailMerge` 设置 + 收件人部件 + MERGEFIELD 域 | IR 需要“合并配置对象”；**执行是 ② 类** |
| 文档变量 | `w:docVars` + `DOCVARIABLE` 域 | 简单键值对 |

**B 组：透传/opaque 处理即可（不设计进语义 IR 的 v1）**

| 长尾项 | 关键事实 | v1 策略 |
|---|---|---|
| MC AlternateContent | `mc:Choice`/`Fallback`；Word 扩展合规红线（[7.1 节](#71-mc-词汇ecma-376-part-3--isoiec-29500-3)） | 读入 opaque 保留；新生成内容不主动写 AC |
| 历史 VML | `w:pict`/`v:`/`o:`/`w10:`；水印、旧文本框、批注框 | 原样保留；不生成 |
| OLE/ActiveX/宏 | `oleObject`/`control`/`vbaProject.bin`；CFB 二进制 | 字节透传（内容类型+关系类型固定） |
| 嵌入包 | 关系类型 `package`（EmbeddedPackage） | 字节透传 |
| 外部关系 | `TargetMode=External`（超链接/外部数据/attachedTemplate） | 生成超链接；外部目标不读取 |
| altChunk | HTML/文本导入位 | 不生成；读入 opaque |
| 主/子文档 | `w:subDoc`/`subDocument` 关系 | 生成器不做；round-trip 保留 |
| 权限范围/customXml range | `w:permStart`/`w:permEnd`、`w:customXml*Range*` | 范围配对与属性透传 |
| 保护与加密 | `documentProtection`（编辑保护）vs MS-OFFCRYPTO（加密） | 编辑保护可生成（哈希需专门算法）；加密不做 |
| 打印/分页/布局差异 | 渲染层，无标准可判定（[9.5 节](#95-字体回退整形与跨环境确定性)） | IR 不承诺像素级；验收以固定 Word 环境为准 |
| OOXML 签名 | `_xmlsignatures/*` | 不生成；round-trip 检测到签名必须显式警告失效 |
| 缩略图/打印机设置 | `docProps/thumbnail.*`、`printerSettings/*.bin` | 透传/隐私清洗开关 |

**C 组：明确不做（v1 范围外）**

- ③ 类云服务（共同创作、AutoSave、Copilot、Dictation、Translate）；
- `.doc`/RTF/Word 2003 XML 输入输出；密码加密产出；IRM；宏内容生成；PDF/HTML 导出（若未来需要，PDF 走独立渲染管线，与 OOXML 生成解耦）。

## 12. 「完整标签/属性」边界：可审计闭包

### 12.1 问题与原则

“OOXML 到底有多少标签/属性？”没有单一答案，因为 Word 世界是开放扩展世界。本文档的立场：**完备性只能以官方 schema（XSD/RELAX NG）为闭包**，且必须给出可复现的提取算法与统计，**不声称任何“手工全量列表”**。以下统计全部由脚本机械解析官方 zip 得出（解析器：lxml，遍历 `xsd:element`/`xsd:attribute` 的 `name` 与 `ref`）。

### 12.2 统计口径（必须随数字一起读）

- **口径 A（主口径）**：对每个 XSD 文件，取该文件内**去重后的声明名集合**（全局 + 局部 `name` 声明，不含 `ref`），再**求和**。这是“该文件定义了多少不同元素/属性名”。
- **口径 B（交叉验证）**：跨文件**并集**（声明 + ref，ref 已核对全部能解析），数值小于口径 A，反映“去重后的真实不同名字”。
- **局部声明**：OOXML 的 XSD 大量使用**局部元素声明**（元素在 `CT_*` 复杂类型内联声明，如 `w:p` 实际上是在 `CT_P` 里声明的局部元素），因此“全局元素”只有部件根（wml 14 个/Strict 13 个）；**元素名全集 = 全局 + 局部声明名的并集**。
- **attributeGroup/继承**：属性除直接声明外，还经 `xsd:attributeGroup`（如 `EG_RPrBase` 展开）与 `xsd:attribute ref`（跨文件，如 `r:id`）引入；命名空间级全量属性名 = 全部 `name` 声明（含 attributeGroup 内）+ `ref` 名（附录 C）。**具体元素上可用的属性集合 = 其类型展开 attributeGroup/ref 后的集合**（机械可算，本项目按需在类型解析器里做展开，不做静态全展开）。
- **类型继承**：`CT_*` 通过 `xsd:complexType` 的 `xs:extension`/`xs:restriction`（如 `CT_RPr` 扩展 `EG_RPrBase`）组织；`ST_*` 是枚举/限制类型。类型名全集见附录 A 统计（complexType/simpleType 计数）。

### 12.3 两层统计结果（本次实测，全部可复现）

**第一层：官方全 bundle**（ECMA-376 zip 中全部 XSD，含 sml/pml/spreadsheetDrawing 等非 Word 词表）：

| bundle | XSD 数 | 元素名（口径 A） | 属性名（口径 A） | 全局元素 | 全局属性 |
|---|---|---|---|---|---|
| Part 1 Strict | 21 | **2,133** | **1,744** | 124 | 14 |
| Part 4 Transitional | 26 | **2,338** | **2,088** | 174 | 67 |
| Part 2 OPC | 4 | **19** | **9** | 9 | 0 |

**第二层：Word 相关闭包**（项目定义；筛选规则：剔除 `pml.xsd`/`sml.xsd`/`dml-spreadsheetDrawing.xsd`，保留 wml、DrawingML 系列、math、relationships、sharedTypes、bibliography、customXml、docProps 系列；Transitional 再加 Word 相关的 3 个 VML schema `vml-main`/`vml-officeDrawing`/`vml-wordprocessingDrawing`）：

| 闭包 | XSD 数 | 命名空间数 | 元素名（口径 A） | 属性名（口径 A） |
|---|---|---|---|---|
| Strict Word 相关 | 18 | 18 | **1,501** | **637** |
| Transitional Word 相关 | 21 | 21 | **1,630** | **948** |
| + OPC | +4 | +4 | +19 | +9 |

**WordprocessingML 本体**（wml.xsd）：Transitional **613** 元素名 / **274** 属性名；Strict **546** / **256**（差异见 8.2）。DrawingML main 321/215；chart 221/25；diagram 65/77；math 124/2；wp 43/22；vml-main 23/106；vml-officeDrawing 32/181；w10 6/6。**单文件明细、每个命名空间的完整元素名/属性名索引见附录 A/B/C**。

### 12.4 提取算法（可复现）

```text
1. 下载官方 zip：ECMA-376 Part 1/2/4（URL 见第 2.1 节），解出 OfficeOpenXML-XMLSchema-{Strict,Transitional}.zip 与 OpenPackagingConventions-XMLSchema.zip；
2. 对每个 *.xsd：解析 xsd:schema → targetNamespace；
3. 元素名：遍历全部 xsd:element，收集 name（全局+局部）与 ref（记入 refs）；
4. 属性名：遍历全部 xsd:attribute，收集 name（全局+局部+attributeGroup 内）与 ref；
5. 全局元素/属性：只统计 xsd:schema 直接子元素；
6. 去重：文件内按名字去重（口径 A）；跨文件并集（口径 B）；
7. 断言：所有 ref 目标均在并集内（已通过，无悬空 ref）。
```

> 上游也可直接使用 [MS-DOCX Appendix A](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/d0a2e301-0ff7-4e9e-9bb7-ff47070dce0a) 的 Word 扩展 schema（w14–w16cei，统计见附录 D）与 [MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de) 附录重跑同一算法，得到 Microsoft 扩展闭包。

### 12.5 Strict/Transitional 的 w 元素差异（实测）

Transitional 独有 67 个 w 元素、Strict 独有 0 个；Transitional 独有元素全部是 legacy 兼容类（代表性：`alignTablesRowByRow`、`autoSpaceLikeWord95`、`doNotUseHTMLParagraphAutoSpacing`、`fldData`、`hMerge`、`legacy`、`mwSmallCaps`、`noTabHangInd`、`doNotVertAlignInTxbx`、`footnoteLayoutLikeWW8`、`doNotSuppressParagraphBorders` 等；完整列表可由第 12.4 节算法在 `strict/wml.xsd` 与 `trans/wml.xsd` 上取差集得到）。

### 12.6 Word 现实的完整闭包 = 规范并集

Word 实际写出的 XML ⊆（ECMA-376 Transitional ∪ [MS-DOCX](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd) 扩展 ∪ [MS-ODRAWXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de) 扩展 ∪ [MS-OEXTXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) ∪ [MS-OWEXML](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0) ∪ 各 MS-* 附录 schema）。**任何单一规范的数字都不是“Word 全量”**；本文档给出的是每份规范的可审计闭包及其并集边界，而不是一个伪造的总数。二进制部件（vbaProject、OLE、printerSettings、嵌入字体、缩略图）不在 XML 词表内，按字节处理。

## 13. 面向多层 IR 的约束与建议

### 13.1 分层与模块边界（建议）

```mermaid
graph LR
    DSL[高层 DSL] --> SIR[语义 IR Semantic IR]
    SIR --> WIR[布局/Word IR Word IR]
    WIR --> EMIT[OPC/OOXML Emit]
    EMIT --> DOCX[(.docx 包)]
    DOCX --> PARSE[OPC/OOXML Parse（round-trip）]
    PARSE --> WIR
```

| 层 | 职责 | 不做什么 |
|---|---|---|
| 高层 DSL | 表达“文档意图”（内容、结构、语义、数据绑定、主题意图） | **不一一映射标签**；不出现 `w:rsidR`/`w:compatSetting` 这类实现细节 |
| 语义 IR（SIR） | 与 Word 无关的文档模型：块/内联树、样式语义、语义字段（编号、引用、目录意图）、数据模型（SDT/customXml）、故事、修订覆盖层 | 不做 twips/EMU 换算；不做页面几何 |
| 布局/Word IR（WIR） | Word 相关的结构模型：节、页眉页脚、样式/主题/编号解析结果、域（instruction+结果）、浮动对象锚定、兼容设置、扩展容器 | 不做分页/断行计算（**分页不可由生成器确定**） |
| OPC/OOXML Emit/Parse | PartGraph + RelationshipGraph、typed QName/值/单位、内容类型、ZIP 序列化；解析侧 unknown 保留 | 不做语义解释 |

### 13.2 capability profile 与支持态

- **capability profile**（项目定义三档）：
  - `strict-core`：Strict 词表的最小可验证子集（文本/样式/表格/节/图片）；
  - `word-transitional`：Word 默认 Transitional 输出（v1 目标档）；
  - `word365-ext`：现代批注、wps 形状、c15/c16 扩展与 cx ChartEx 图表等（长尾档）。
- **每个 DSL 功能标注支持态**：`Native`（IR 原生建模）/ `Fallback`（降级表示，如 SDT → 普通段落）/ `Passthrough`（opaque 透传）/ `Unsupported`（显式报错或 escape hatch）。**禁止静默丢弃**。

#### 13.2.1 当前 v0.17 create-new capability

当前 Rust 实现已经把本文档中的一组高频/长尾格式能力落到 typed `word-transitional` 输出：

- **字符/样式**：paragraph/character 两类 typed style catalog；`w:rStyle` span；`w:rFonts` 的 ascii/hAnsi/eastAsia/cs literal/theme 四槽；中文字号到 half-points；`w:w`、`w:spacing`、`w:position`、`w:kern`；underline color、highlight、caps/smallCaps、strike/dstrike、outline/shadow/emboss/imprint/vanish。相互冲突的 UI effects 在 Core 拒绝，不依赖 Word 的隐式优先级。
- **段落**：`w:jc=distribute`、`w:bidi` 阅读顺序、六态 `w:textDirection` 水平/垂直文字流、`w:outlineLvl`、twips 与 hundredth-character 两组 `w:ind` 属性、三种 line-spacing rule、pagination、tabs、`w:pBdr`、`w:shd`、grid/line-number suppression、hyphenation、CJK punctuation/auto-spacing/text-alignment 开关。paragraph style 与 direct paragraph 复用同一 typed format，显式 false 生成 `w:val="0"`。
- **节级行号**：typed `countBy/start/restart/distance` 在 `w:sectPr` 中生成 `w:lnNumType`；paragraph include/suppress 与 section numbering plan 分离。
- **floating textbox**：semantic anchor/wrap/insets/z-order/locks 经独立 HIR flow 和 MIR story 降为 `w:drawing/wp:anchor/a:graphic/wps:wsp/wps:txbx/w:txbxContent`。square/tight/through 显式携带必需的 `wrapText`；tight/through 生成 wrap polygon；drawing ID 与 nested image 在所属 part 内统一分配；`wp/a/wps` namespace 按需声明。
- 每条新路径都保持 deterministic bytes、error-with-zero-output 与 OOXML schema closure；集成测试使用 `ooxmlsdk 0.13` 的 `mce + validators` profile 验证生成包。

这里的 `wps` 是 Microsoft Word 2010 extension namespace，因此该文本框切片不是 Strict-Core 输出。当前只生成无填充矩形文本框，不宣称覆盖自由形状、shape fill/stroke/effects、rotation、group/canvas、VML fallback、linked textboxes、layout engine 或 round-trip preservation；这些仍按本研究的 capability profile 单独建模，不能由 textbox 支持推断为“全部 floating drawing 已实现”。

### 13.3 数据模型硬约束（来自第 5–12 节事实）

1. **有序性**：XML 子元素顺序由 XSD 内容模型严格规定（`w:pPr` 先于内容、`w:tblPr` 先于 `w:tblGrid` 等）。**IR 用有序序列，禁止无序 map 表达父子**；emit 前按词表顺序校验。
2. **类型化值**：`w:val` 语义由父元素决定；枚举、整数、量纲（twips/half-points/EMU/percent/`auto`）必须 typed，禁止字符串通用化。
3. **QName 与命名空间**：全程 typed QName（前缀只是序列化别名）；命名空间表随 profile 固定（Transitional：`schemas.openxmlformats.org`；见 4.4/8.3）。
4. **域是独立小语言**：Field = {kind, instruction 源码, cachedResult, dirty/locked}；**instruction 与 cached result 成对持久化**；不“解释”域语义（[5.5 节](#55-域fields独立的小语言不是-xml-标签)）。
5. **故事（story）与范围（range）/ID 作用域**：正文、页眉页脚、脚注尾注、文本框、批注是并列故事，各有独立内容流；书签 id、`w:id`、`w14:paraId`、rsid 等 ID 有各自的唯一性作用域。
6. **资源去重**：只对语义上不可变、允许共享的图片/字体等资源按内容寻址去重；OLE/ActiveX/嵌入包默认保持独立部件，除非 IR 明确表示“同一对象”，避免用户在 Word 中编辑一处时意外改变多处引用。
7. **RTL/文本保序**：逻辑顺序即文件顺序（[9.3 节](#93-复杂脚本与双向文字rtl)）。

### 13.4 两种模式（必须分家）

- **create-new**：从 DSL/SIR 全新构建包。默认 emit 最小合法 Transitional 包（不含 rsid、不含 `w:lastRenderedPageBreak`、不写未知命名空间）。
- **round-trip-preserve**：读入既有 docx → WIR → 写回。**对未知元素/属性/MC/扩展命名空间做 opaque 字节保留**（锚定在 XML 树上，不解析、不重序、不归一化）；只替换“用户明确修改的子树”。**禁止对未知扩展“解析后重序/归一化”**。round-trip 不做字节级等价承诺，但未知内容必须原样返回。

### 13.5 escape hatch

- **raw escape hatch（显式、unsafe 标记）**：DSL/SIR 提供“原始 OOXML 片段”通道（限定命名空间白名单 + 显式标注 `unsafe`），经 WIR 原样嵌入；用于 VML、compatSetting、扩展属性等长尾。
- **部件级透传**：无法建模的二进制/XML 部件（vbaProject、OLE、printerSettings、customXml item、glossary、chart/diagram 全套）整体透传。

### 13.6 验证策略

1. **结构验证**：emit 后对每个部件按官方 XSD 校验（Strict/Transitional 各用其 schema；`w:conformance` 与命名空间族必须一致）；再用 RELAX NG 交叉验证（官方两种 schema 并存，见 2.1）。
2. **包验证**：`[Content_Types].xml` 无歧义、关系无悬空、部件名合法、ZIP 约束（Part 2）。
3. **MC 合规**：凡写入非 Transitional 命名空间（w14 等）必须配套 `mc:Ignorable` 或 extLst（[7.1 节](#71-mc-词汇ecma-376-part-3--isoiec-29500-3)红线）。
4. **行为验证（真值）**：以固定 Word 环境（明确版本/语言/字体集）打开 + 保存做回归：结构 diff + 关键属性 diff + 视觉快照。**布局验收只在固定环境承诺**（[9.5 节](#95-字体回退整形与跨环境确定性)）。
5. **round-trip 回归**：未知内容回写一致性（字节级比较原样子树）；签名包检测与警告（[4.5 节](#45-opc-数字签名part-2)）。

## 14. 术语表

| 术语 | 定义 |
|---|---|
| OOXML | Office Open XML 文件格式（ECMA-376/ISO 29500）的总称 |
| OPC | Open Packaging Conventions：包/部件/关系/内容类型模型（ECMA-376 Part 2 / ISO 29500-2） |
| Part（部件） | 包内一个命名条目（XML 或二进制），有内容类型 |
| Relationship（关系） | 源部件→目标的带类型有向边（`Id`/`Type`/`Target`/`TargetMode`） |
| Content Type（内容类型） | 部件媒体类型（`application/vnd.openxmlformats-officedocument.*`） |
| WordprocessingML | Word 文档词表（`w` 命名空间） |
| DrawingML | 绘图词表（`a`/`wp`/`pic`/`c`/`dgm`/`lc` 等命名空间） |
| OMML | Office Math Markup Language（`m` 命名空间），Word 公式 |
| VML | 旧矢量标记语言（`v`/`o`/`w10`，仅 Transitional） |
| MC / MCE | Markup Compatibility（可扩展性）：`AlternateContent`/`Choice`/`Fallback` + `Ignorable` 等（Part 3） |
| Strict / Transitional | 两套词表/命名空间族：ISO purl URI vs schemas.openxmlformats.org URI |
| Story（故事） | 并列的独立内容流：正文、页眉页脚、脚注尾注、文本框、批注 |
| Run（`w:r`） | 具有同一 run 属性（rPr）的连续文本片段 |
| Field（域） | 域代码指令 + 缓存结果（`fldSimple` 或 `fldChar` 组） |
| SDT | Structured Document Tag（内容控件，`w:sdt`） |
| rsid | 修订会话标识（Word 用于合并/指纹） |
| customXml | 自定义 XML 数据存储部件（`customXml/itemN.xml`） |
| altChunk | `w:altChunk`：HTML/文本导入占位 |
| wps/wpg/wpc | Word 2010+ 形状/组/画布扩展命名空间 |
| CFB | Compound File Binary（OLE 复合文档；`.doc`、vbaProject、OLE 对象载体） |
| Flat OPC | OOXML 包的单 XML 序列化（`pkg:` 命名空间，非 ZIP） |
| IRM | Information Rights Management（服务端权限管理） |
| twips / EMU | 长度单位：1 twip = 1/20 pt；1 EMU = 1/914400 in |
| conformance | 根元素属性，声明文档遵循 Strict/Transitional |
| ExtLst | `extLst`/`ext uri="…"`：标准定义的扩展挂载点 |

## 15. 参考资料（只收一手来源）

**标准（规范本体）**

1. [ECMA-376 官方页面（5th edition；Part 1 2016 / Part 2 2021 / Part 3 2015 / Part 4 2016，含全部历史版本存档）](https://ecma-international.org/publications-and-standards/standards/ecma-376/)
2. [ECMA-376 Part 1 Fundamentals And Markup Language Reference（zip，含 Strict XSD/RELAX NG）](https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip)
3. [ECMA-376 Part 2 Open Packaging Conventions（zip，含 OPC XSD）](https://ecma-international.org/wp-content/uploads/ECMA-376-2_5th_edition_december_2021.zip)
4. [ECMA-376 Part 3 Markup Compatibility and Extensibility（zip）](https://ecma-international.org/wp-content/uploads/ECMA-376-3_5th_edition_december_2015.zip)
5. [ECMA-376 Part 4 Transitional Migration Features（zip，含 Transitional XSD，5 个 VML schema）](https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip)
6. [ISO/IEC 29500-1:2016（ISO 页面，Edition 4）](https://www.iso.org/standard/71691.html)
7. [ISO/IEC 29500-2:2021](https://www.iso.org/standard/77818.html)
8. [ISO/IEC 29500-3:2015](https://www.iso.org/standard/65533.html)
9. [ISO/IEC 29500-4:2016](https://www.iso.org/standard/71692.html)
10. [ISO/IEC FDIS 29500-1（下一版）](https://www.iso.org/standard/85626.html)

**Microsoft Open Specifications（Word 现实闭包）**

11. [MS-OFFSTANDLP：Office Standards 总目录（全部 MS-* 规范的入口与 PDF/DOCX 下载）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)
12. [MS-DOCX：Word Extensions to the Office Open XML (.docx) File Format（23.0）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)
13. [MS-DOCX Appendix A：Full XML Schemas（w14–w16cei 扩展 schema 闭包）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/d0a2e301-0ff7-4e9e-9bb7-ff47070dce0a)
14. [MS-OI29500：Office Implementation Information for ISO/IEC 29500（25.0）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/)
15. [MS-ODRAWXML：Office Drawing Extensions to Office Open XML（34.0）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/06cff208-c6e1-4db7-bb68-665135e5f0de)
16. [MS-OFFCRYPTO：Office Document Cryptography Structure](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/3c34d72a-1a61-4b52-a893-196f9157f083)
17. [MS-CFB：Compound File Binary File Format](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-cfb/53989ce4-7b05-4f8d-829b-d08d6148375b)
18. [MS-OVBA：Office VBA File Format](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/575462ba-bf67-4190-9fac-c275523c75fc)
19. [MS-OSHARED：Office Implementation Information for Common File Format Structures](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-oshared/d93502fa-5b8f-4f47-a3fe-5574046f4b8d)
20. [MS-OE376 / MS-OEXTXML / MS-OWEXML / MS-CUSTOMUI / MS-OFFMACRO / MS-OREACTXML / MS-OTASKXML 等（经 MS-OFFSTANDLP 总目录进入）](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-offstandlp/d5784a8b-7070-466b-befa-b7bf3724c6f0)

**Word 应用与域代码**

21. [Word 域代码列表（Microsoft 支持）](https://support.microsoft.com/en-us/office/list-of-field-codes-in-word-1ad6d91a-55a7-4a8d-b535-cf7888659a51)
22. [Word VBA 对象模型（Microsoft Learn）](https://learn.microsoft.com/en-us/office/vba/api/overview/word)

**基础规范（Unicode/OpenType/W3C/其他）**

23. [Unicode 最新版本](https://www.unicode.org/versions/latest/) · [UAX #9 双向算法](https://www.unicode.org/reports/tr9/) · [UAX #11 East Asian Width](https://www.unicode.org/reports/tr11/) · [UAX #14 断行](https://www.unicode.org/reports/tr14/) · [UAX #24 脚本](https://www.unicode.org/reports/tr24/) · [UAX #29 文本分段](https://www.unicode.org/reports/tr29/) · [UAX #50 垂直定向](https://www.unicode.org/reports/tr50/)
24. [OpenType 规范](https://learn.microsoft.com/en-us/typography/opentype/spec/) · [OpenType 特性列表](https://learn.microsoft.com/en-us/typography/opentype/spec/featurelist)
25. [XML 1.0（W3C）](https://www.w3.org/TR/xml/) · [XML Namespaces 1.0](https://www.w3.org/TR/xml-names/) · [XML Schema 1.0](https://www.w3.org/TR/xmlschema-1/)
26. [RELAX NG 规范](https://relaxng.org/spec-20011203.html) · [ISO/IEC 19757-4（NVDL）](https://www.iso.org/standard/38615.html)
27. [DCMI 术语（Dublin Core）](https://www.dublincore.org/specifications/dublin-core/dcmi-terms/) · [RFC 4180（CSV）](https://www.rfc-editor.org/rfc/rfc4180)
28. [ECMA-376 OOXML 概览白皮书](https://ecma-international.org/wp-content/uploads/OpenXML-White-Paper.pdf)

> 注：ISO 页面提供免费摘要/生命周期，正文需购买；**ECMA-376 是同一内容的免费官方文本**，本文档所有 schema 统计均直接来自 ECMA-376 官方 zip。Microsoft 规范正文可经上述 Learn 页面或各页 PDF/DOCX 下载获得。

## 附录 A：Word 相关 XSD 文件表与统计

> 统计口径见第 12.2 节（口径 A：文件内声明名去重后求和；全局元素/属性 = schema 直接子元素；局部元素声明 = 内联 `name` 声明数）。文件均来自官方 [ECMA-376 5th 版 zip](https://ecma-international.org/publications-and-standards/standards/ecma-376/)（Part 1 Strict / Part 4 Transitional / Part 2 OPC）。

| 文件 | 命名空间 | 全局元素 | 全局属性 | complexType | simpleType | attributeGroup | group | 局部元素声明 | 去重元素名 | 去重属性名 |
|---|---|---|---|---|---|---|---|---|---|---|
| `strict/dml-chart.xsd` | `http://purl.oclc.org/ooxml/drawingml/chart` | 3 | 0 | 136 | 60 | 0 | 11 | 440 | 220 | 25 |
| `strict/dml-chartDrawing.xsd` | `http://purl.oclc.org/ooxml/drawingml/chartDrawing` | 0 | 0 | 14 | 1 | 0 | 2 | 43 | 29 | 4 |
| `strict/dml-diagram.xsd` | `http://purl.oclc.org/ooxml/drawingml/diagram` | 11 | 0 | 58 | 66 | 3 | 0 | 122 | 65 | 77 |
| `strict/dml-lockedCanvas.xsd` | `http://purl.oclc.org/ooxml/drawingml/lockedCanvas` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| `strict/dml-main.xsd` | `http://purl.oclc.org/ooxml/drawingml/main` | 8 | 0 | 231 | 87 | 2 | 26 | 467 | 321 | 215 |
| `strict/dml-picture.xsd` | `http://purl.oclc.org/ooxml/drawingml/picture` | 1 | 0 | 2 | 0 | 0 | 0 | 5 | 6 | 0 |
| `strict/dml-wordprocessingDrawing.xsd` | `http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing` | 5 | 0 | 20 | 7 | 0 | 1 | 59 | 43 | 22 |
| `strict/shared-additionalCharacteristics.xsd` | `http://purl.oclc.org/ooxml/officeDocument/characteristics` | 1 | 0 | 2 | 1 | 0 | 0 | 1 | 2 | 4 |
| `strict/shared-bibliography.xsd` | `http://purl.oclc.org/ooxml/officeDocument/bibliography` | 1 | 0 | 7 | 1 | 0 | 0 | 76 | 75 | 3 |
| `strict/shared-commonSimpleTypes.xsd` | `http://purl.oclc.org/ooxml/officeDocument/sharedTypes` | 0 | 0 | 0 | 21 | 0 | 0 | 0 | 0 | 0 |
| `strict/shared-customXmlDataProperties.xsd` | `http://purl.oclc.org/ooxml/officeDocument/customXml` | 1 | 0 | 3 | 0 | 0 | 0 | 2 | 3 | 2 |
| `strict/shared-customXmlSchemaProperties.xsd` | `http://purl.oclc.org/ooxml/schemaLibrary/main` | 1 | 0 | 2 | 0 | 0 | 0 | 1 | 2 | 4 |
| `strict/shared-documentPropertiesCustom.xsd` | `http://purl.oclc.org/ooxml/officeDocument/customProperties` | 1 | 0 | 2 | 0 | 0 | 0 | 1 | 2 | 4 |
| `strict/shared-documentPropertiesExtended.xsd` | `http://purl.oclc.org/ooxml/officeDocument/extendedProperties` | 1 | 0 | 4 | 0 | 0 | 0 | 27 | 28 | 0 |
| `strict/shared-documentPropertiesVariantTypes.xsd` | `http://purl.oclc.org/ooxml/officeDocument/docPropsVTypes` | 34 | 0 | 6 | 4 | 0 | 0 | 0 | 34 | 5 |
| `strict/shared-math.xsd` | `http://purl.oclc.org/ooxml/officeDocument/math` | 3 | 0 | 72 | 14 | 0 | 3 | 174 | 124 | 2 |
| `strict/shared-relationshipReference.xsd` | `http://purl.oclc.org/ooxml/officeDocument/relationships` | 0 | 14 | 0 | 1 | 0 | 0 | 0 | 0 | 14 |
| `strict/wml.xsd` | `http://purl.oclc.org/ooxml/wordprocessingml/main` | 13 | 0 | 279 | 107 | 2 | 24 | 691 | 546 | 256 |
| `trans/dml-chart.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/chart` | 3 | 0 | 136 | 68 | 0 | 11 | 441 | 221 | 25 |
| `trans/dml-chartDrawing.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/chartDrawing` | 0 | 0 | 14 | 1 | 0 | 2 | 43 | 29 | 4 |
| `trans/dml-diagram.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/diagram` | 11 | 0 | 58 | 66 | 3 | 0 | 122 | 65 | 77 |
| `trans/dml-lockedCanvas.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| `trans/dml-main.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/main` | 8 | 0 | 231 | 94 | 2 | 26 | 467 | 321 | 215 |
| `trans/dml-picture.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/picture` | 1 | 0 | 2 | 0 | 0 | 0 | 5 | 6 | 0 |
| `trans/dml-wordprocessingDrawing.xsd` | `http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing` | 5 | 0 | 20 | 7 | 0 | 1 | 59 | 43 | 22 |
| `trans/shared-additionalCharacteristics.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/characteristics` | 1 | 0 | 2 | 1 | 0 | 0 | 1 | 2 | 4 |
| `trans/shared-bibliography.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/bibliography` | 1 | 0 | 7 | 1 | 0 | 0 | 76 | 75 | 3 |
| `trans/shared-commonSimpleTypes.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes` | 0 | 0 | 0 | 28 | 0 | 0 | 0 | 0 | 0 |
| `trans/shared-customXmlDataProperties.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/customXml` | 1 | 0 | 3 | 0 | 0 | 0 | 2 | 3 | 2 |
| `trans/shared-customXmlSchemaProperties.xsd` | `http://schemas.openxmlformats.org/schemaLibrary/2006/main` | 1 | 0 | 2 | 0 | 0 | 0 | 1 | 2 | 4 |
| `trans/shared-documentPropertiesCustom.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/custom-properties` | 1 | 0 | 2 | 0 | 0 | 0 | 1 | 2 | 4 |
| `trans/shared-documentPropertiesExtended.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/extended-properties` | 1 | 0 | 4 | 0 | 0 | 0 | 27 | 28 | 0 |
| `trans/shared-documentPropertiesVariantTypes.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes` | 34 | 0 | 6 | 4 | 0 | 0 | 0 | 34 | 5 |
| `trans/shared-math.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/math` | 3 | 0 | 72 | 14 | 0 | 3 | 174 | 124 | 2 |
| `trans/shared-relationshipReference.xsd` | `http://schemas.openxmlformats.org/officeDocument/2006/relationships` | 0 | 14 | 0 | 1 | 0 | 0 | 0 | 0 | 14 |
| `trans/vml-main.xsd` | `urn:schemas-microsoft-com:vml` | 21 | 0 | 23 | 12 | 16 | 1 | 2 | 23 | 106 |
| `trans/vml-officeDrawing.xsd` | `urn:schemas-microsoft-com:office:office` | 19 | 53 | 25 | 23 | 0 | 0 | 13 | 32 | 181 |
| `trans/vml-presentationDrawing.xsd` | `urn:schemas-microsoft-com:office:powerpoint` | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 2 | 1 |
| `trans/vml-spreadsheetDrawing.xsd` | `urn:schemas-microsoft-com:office:excel` | 1 | 0 | 1 | 2 | 0 | 0 | 67 | 68 | 1 |
| `trans/vml-wordprocessingDrawing.xsd` | `urn:schemas-microsoft-com:office:word` | 6 | 0 | 3 | 6 | 0 | 0 | 0 | 6 | 6 |
| `trans/wml.xsd` | `http://schemas.openxmlformats.org/wordprocessingml/2006/main` | 14 | 0 | 285 | 110 | 3 | 24 | 770 | 613 | 274 |

**OPC（Part 2，2021-12）**：

| 文件 | 命名空间 | 全局元素 | 全局属性 | complexType | simpleType |
|---|---|---|---|---|---|
| `opc/opc-contentTypes.xsd` | `http://schemas.openxmlformats.org/package/2006/content-types` | 3 | 0 | 3 | 2 |
| `opc/opc-coreProperties.xsd` | `http://schemas.openxmlformats.org/package/2006/metadata/core-properties` | 1 | 0 | 3 | 0 |
| `opc/opc-digSig.xsd` | `http://schemas.openxmlformats.org/package/2006/digital-signature` | 3 | 0 | 3 | 2 |
| `opc/opc-relationships.xsd` | `http://schemas.openxmlformats.org/package/2006/relationships` | 2 | 0 | 2 | 1 |

> 附：`strict/wml.xsd` 与 `trans/wml.xsd` 的元素名差集（Transitional 独有 67 个、Strict 独有 0 个）由第 12.4 节算法取差集即可复现，代表性元素见第 8.2 节。RELAX NG 等价形式见 [Part 1/Part 4 zip](https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip) 内 `OfficeOpenXML-RELAXNG-{Strict,Transitional}.zip`（WordprocessingML 为 `wml.rnc` + 14 个分部件 start 文件，另含 `WordprocessingML_Mail_Merge_Recipient_Data.rnc`）。

## 附录 B：Word 相关命名空间全量元素名索引

> 口径：`{文件}` 中全部 `xsd:element` 声明的 `name`（全局+局部声明）与 `ref` 的并集，按字典序；即该命名空间词表可以出现的全部元素名。ref 目标在本表集合内（已核对无悬空 ref）。Strict 与 Transitional 的差异见第 8 节与附录 A。

### w (Transitional) — `trans/wml.xsd`（613 个元素名）

`abstractNum` `abstractNumId` `active` `activeRecord` `activeWritingStyle` `addressFieldName` `adjustLineHeightInTable` `adjustRightInd` `alias` `aliases` `alignBordersAndEdges` `alignTablesRowByRow`
`allowPNG` `allowSpaceOfSameStyleInTable` `altChunk` `altChunkPr` `altName` `alwaysMergeEmptyNamespace` `alwaysShowPlaceholderText` `annotationRef` `applyBreakingRules` `attachedSchema` `attachedTemplate` `attr`
`autoCaption` `autoCaptions` `autoFormatOverride` `autoHyphenation` `autoRedefine` `autoSpaceDE` `autoSpaceDN` `autoSpaceLikeWord95` `autofitToFirstFixedWidthCell` `b` `bCs` `background`
`balanceSingleByteDoubleByteWidth` `bar` `basedOn` `bdo` `bdr` `behavior` `behaviors` `between` `bibliography` `bidi` `bidiVisual` `blockQuote`
`body` `bodyDiv` `bookFoldPrinting` `bookFoldPrintingSheets` `bookFoldRevPrinting` `bookmarkEnd` `bookmarkStart` `bordersDoNotSurroundFooter` `bordersDoNotSurroundHeader` `bottom` `br` `cachedColBalance`
`calcOnExit` `calendar` `cantSplit` `caps` `caption` `captions` `category` `cellDel` `cellIns` `cellMerge` `characterSpacingControl` `charset`
`checkBox` `checkErrors` `checked` `citation` `clickAndTypeStyle` `clrSchemeMapping` `cnfStyle` `col` `colDelim` `color` `cols` `column`
`comboBox` `comment` `commentRangeEnd` `commentRangeStart` `commentReference` `comments` `compat` `compatSetting` `connectString` `consecutiveHyphenLimit` `contentPart` `contextualSpacing`
`continuationSeparator` `control` `convMailMergeEsc` `cr` `cs` `customXml` `customXmlDelRangeEnd` `customXmlDelRangeStart` `customXmlInsRangeEnd` `customXmlInsRangeStart` `customXmlMoveFromRangeEnd` `customXmlMoveFromRangeStart`
`customXmlMoveToRangeEnd` `customXmlMoveToRangeStart` `customXmlPr` `dataBinding` `dataSource` `dataType` `date` `dateFormat` `dayLong` `dayShort` `ddList` `decimalSymbol`
`default` `defaultTabStop` `defaultTableStyle` `del` `delInstrText` `delText` `description` `destination` `dir` `dirty` `displayBackgroundShape` `displayHangulFixedWidth`
`displayHorizontalDrawingGridEvery` `displayVerticalDrawingGridEvery` `div` `divBdr` `divId` `divs` `divsChild` `doNotAutoCompressPictures` `doNotAutofitConstrainedTables` `doNotBreakConstrainedForcedTable` `doNotBreakWrappedTables` `doNotDemarcateInvalidXml`
`doNotDisplayPageBoundaries` `doNotEmbedSmartTags` `doNotExpandShiftReturn` `doNotHyphenateCaps` `doNotIncludeSubdocsInStats` `doNotLeaveBackslashAlone` `doNotOrganizeInFolder` `doNotRelyOnCSS` `doNotSaveAsSingleFile` `doNotShadeFormData` `doNotSnapToGridInCell` `doNotSuppressBlankLines`
`doNotSuppressIndentation` `doNotSuppressParagraphBorders` `doNotTrackFormatting` `doNotTrackMoves` `doNotUseEastAsianBreakRules` `doNotUseHTMLParagraphAutoSpacing` `doNotUseIndentAsNumberingTabStop` `doNotUseLongFileNames` `doNotUseMarginsForDrawingGridOrigin` `doNotValidateAgainstSchema` `doNotVertAlignCellWithSp` `doNotVertAlignInTxbx`
`doNotWrapTextWithPunct` `docDefaults` `docGrid` `docPart` `docPartBody` `docPartCategory` `docPartGallery` `docPartList` `docPartObj` `docPartPr` `docPartUnique` `docParts`
`docVar` `docVars` `document` `documentProtection` `documentType` `drawing` `drawingGridHorizontalOrigin` `drawingGridHorizontalSpacing` `drawingGridVerticalOrigin` `drawingGridVerticalSpacing` `dropDownList` `dstrike`
`dynamicAddress` `eastAsianLayout` `effect` `em` `embedBold` `embedBoldItalic` `embedItalic` `embedRegular` `embedSystemFonts` `embedTrueTypeFonts` `emboss` `enabled`
`encoding` `end` `endnote` `endnotePr` `endnoteRef` `endnoteReference` `endnotes` `entryMacro` `equation` `evenAndOddHeaders` `exitMacro` `fHdr`
`family` `ffData` `fieldMapData` `fitText` `flatBorders` `fldChar` `fldData` `fldSimple` `font` `fonts` `footerReference` `footnote`
`footnoteLayoutLikeWW8` `footnotePr` `footnoteRef` `footnoteReference` `footnotes` `forceUpgrade` `forgetLastTabAlignment` `formProt` `format` `formsDesign` `frame` `frameLayout`
`framePr` `frameset` `framesetSplitbar` `ftr` `gallery` `glossaryDocument` `gridAfter` `gridBefore` `gridCol` `gridSpan` `group` `growAutofit`
`guid` `gutterAtTop` `hMerge` `hdr` `hdrShapeDefaults` `header` `headerReference` `headerSource` `headers` `helpText` `hidden` `hideGrammaticalErrors`
`hideMark` `hideSpellingErrors` `highlight` `hps` `hpsBaseText` `hpsRaise` `hyperlink` `hyphenationZone` `i` `iCs` `id` `ignoreMixedContent`
`ilvl` `imprint` `ind` `ins` `insideH` `insideV` `instrText` `isLgl` `jc` `keepLines` `keepNext` `kern`
`kinsoku` `label` `lang` `lastRenderedPageBreak` `latentStyles` `layoutRawTableWidth` `layoutTableRowsApart` `left` `legacy` `lid` `lineWrapLikeWord6` `link`
`linkStyles` `linkToQuery` `linkedToFile` `listEntry` `listItem` `listSeparator` `lnNumType` `lock` `locked` `longDesc` `lsdException` `lvl`
`lvlJc` `lvlOverride` `lvlPicBulletId` `lvlRestart` `lvlText` `mailAsAttachment` `mailMerge` `mailSubject` `mainDocumentType` `mappedName` `marBottom` `marH`
`marLeft` `marRight` `marTop` `marW` `matchSrc` `maxLength` `mirrorIndents` `mirrorMargins` `monthLong` `monthShort` `moveFrom` `moveFromRangeEnd`
`moveFromRangeStart` `moveTo` `moveToRangeEnd` `moveToRangeStart` `movie` `multiLevelType` `mwSmallCaps` `name` `next` `noBorder` `noBreakHyphen` `noColumnBalance`
`noEndnote` `noExtraLineSpacing` `noLeading` `noLineBreaksAfter` `noLineBreaksBefore` `noProof` `noPunctuationKerning` `noResizeAllowed` `noSpaceRaiseLower` `noTabHangInd` `noWrap` `notTrueType`
`nsid` `num` `numFmt` `numId` `numIdMacAtCleanup` `numPicBullet` `numPr` `numRestart` `numStart` `numStyleLink` `numbering` `numberingChange`
`oMath` `object` `objectEmbed` `objectLink` `odso` `optimizeForBrowser` `outline` `outlineLvl` `overflowPunct` `p` `pBdr` `pPr`
`pPrChange` `pPrDefault` `pStyle` `pageBreakBefore` `panose1` `paperSrc` `permEnd` `permStart` `personal` `personalCompose` `personalReply` `pgBorders`
`pgMar` `pgNum` `pgNumType` `pgSz` `pict` `picture` `pitch` `pixelsPerInch` `placeholder` `pos` `position` `printBodyTextBeforeHeader`
`printColBlack` `printFormsData` `printFractionalCharacterWidth` `printPostScriptOverText` `printTwoOnOne` `printerSettings` `proofErr` `proofState` `ptab` `qFormat` `query` `r`
`rFonts` `rPr` `rPrChange` `rPrDefault` `rStyle` `readModeInkLockDown` `recipientData` `recipients` `relyOnVML` `removeDateAndTime` `removePersonalInformation` `result`
`revisionView` `richText` `right` `rsid` `rsidRoot` `rsids` `rt` `rtl` `rtlGutter` `ruby` `rubyAlign` `rubyBase`
`rubyPr` `saveFormsData` `saveInvalidXml` `savePreviewPicture` `saveSmartTagsAsXml` `saveSubsetFonts` `saveThroughXslt` `saveXmlDataOnly` `scrollbar` `sdt` `sdtContent` `sdtEndPr`
`sdtPr` `sectPr` `sectPrChange` `selectFldWithFirstOrLastChar` `semiHidden` `separator` `settings` `shadow` `shapeDefaults` `shapeLayoutLikeWW8` `shd` `showBreaksInFrames`
`showEnvelope` `showXMLTags` `showingPlcHdr` `sig` `size` `sizeAuto` `smallCaps` `smartTag` `smartTagPr` `smartTagType` `snapToGrid` `softHyphen`
`sourceFileName` `spaceForUL` `spacing` `spacingInWholePoints` `specVanish` `splitPgBreakAndParaMark` `src` `start` `startOverride` `statusText` `storeMappedDataAs` `strictFirstAndLastChars`
`strike` `style` `styleLink` `styleLockQFSet` `styleLockTheme` `stylePaneFormatFilter` `stylePaneSortMethod` `styles` `subDoc` `subFontBySize` `suff` `summaryLength`
`suppressAutoHyphens` `suppressBottomSpacing` `suppressLineNumbers` `suppressOverlap` `suppressSpBfAfterPgBrk` `suppressSpacingAtTopOfPage` `suppressTopSpacing` `suppressTopSpacingWP` `swapBordersFacingPages` `sym` `sz` `szCs`
`t` `tab` `tabIndex` `table` `tabs` `tag` `targetScreenSz` `tbl` `tblBorders` `tblCaption` `tblCellMar` `tblCellSpacing`
`tblDescription` `tblGrid` `tblGridChange` `tblHeader` `tblInd` `tblLayout` `tblLook` `tblOverlap` `tblPr` `tblPrChange` `tblPrEx` `tblPrExChange`
`tblStyle` `tblStyleColBandSize` `tblStylePr` `tblStyleRowBandSize` `tblW` `tblpPr` `tc` `tcBorders` `tcFitText` `tcMar` `tcPr` `tcPrChange`
`tcW` `temporary` `text` `textAlignment` `textDirection` `textInput` `textboxTightWrap` `themeFontLang` `title` `titlePg` `tl2br` `tmpl`
`top` `topLinePunct` `tr` `tr2bl` `trHeight` `trPr` `trPrChange` `trackRevisions` `truncateFontHeightsLikeWP6` `txbxContent` `type` `types`
`u` `udl` `uiPriority` `ulTrailSpace` `underlineTabInNumList` `unhideWhenUsed` `uniqueTag` `updateFields` `useAltKinsokuLineBreakRules` `useAnsiKerningPairs` `useFELayout` `useNormalStyleForList`
`usePrinterMetrics` `useSingleBorderforContiguousCells` `useWord2002TableStyleRules` `useWord97LineBreakRules` `useXSLTWhenSaving` `vAlign` `vMerge` `vanish` `vertAlign` `view` `viewMergedData` `w`
`wAfter` `wBefore` `webHidden` `webSettings` `widowControl` `wordWrap` `wpJustification` `wpSpaceWidth` `wrapTrailSpaces` `writeProtection` `yearLong` `yearShort`
`zoom`

### w (Strict) — `strict/wml.xsd`（546 个元素名）

`abstractNum` `abstractNumId` `active` `activeRecord` `activeWritingStyle` `addressFieldName` `adjustLineHeightInTable` `adjustRightInd` `alias` `aliases` `alignBordersAndEdges` `allowPNG`
`altChunk` `altChunkPr` `altName` `alwaysMergeEmptyNamespace` `alwaysShowPlaceholderText` `annotationRef` `applyBreakingRules` `attachedSchema` `attachedTemplate` `attr` `autoCaption` `autoCaptions`
`autoFormatOverride` `autoHyphenation` `autoRedefine` `autoSpaceDE` `autoSpaceDN` `b` `bCs` `background` `balanceSingleByteDoubleByteWidth` `bar` `basedOn` `bdo`
`bdr` `behavior` `behaviors` `between` `bibliography` `bidi` `bidiVisual` `blockQuote` `body` `bodyDiv` `bookFoldPrinting` `bookFoldPrintingSheets`
`bookFoldRevPrinting` `bookmarkEnd` `bookmarkStart` `bordersDoNotSurroundFooter` `bordersDoNotSurroundHeader` `bottom` `br` `calcOnExit` `calendar` `cantSplit` `caps` `caption`
`captions` `category` `cellDel` `cellIns` `cellMerge` `characterSpacingControl` `charset` `checkBox` `checkErrors` `checked` `citation` `clickAndTypeStyle`
`clrSchemeMapping` `cnfStyle` `col` `colDelim` `color` `cols` `column` `comboBox` `comment` `commentRangeEnd` `commentRangeStart` `commentReference`
`comments` `compat` `compatSetting` `connectString` `consecutiveHyphenLimit` `contentPart` `contextualSpacing` `continuationSeparator` `control` `cr` `cs` `customXml`
`customXmlDelRangeEnd` `customXmlDelRangeStart` `customXmlInsRangeEnd` `customXmlInsRangeStart` `customXmlMoveFromRangeEnd` `customXmlMoveFromRangeStart` `customXmlMoveToRangeEnd` `customXmlMoveToRangeStart` `customXmlPr` `dataBinding` `dataSource` `dataType`
`date` `dateFormat` `dayLong` `dayShort` `ddList` `decimalSymbol` `default` `defaultTabStop` `defaultTableStyle` `del` `delInstrText` `delText`
`description` `destination` `dir` `dirty` `displayBackgroundShape` `displayHorizontalDrawingGridEvery` `displayVerticalDrawingGridEvery` `div` `divBdr` `divId` `divs` `divsChild`
`doNotAutoCompressPictures` `doNotDemarcateInvalidXml` `doNotDisplayPageBoundaries` `doNotEmbedSmartTags` `doNotExpandShiftReturn` `doNotHyphenateCaps` `doNotIncludeSubdocsInStats` `doNotLeaveBackslashAlone` `doNotOrganizeInFolder` `doNotRelyOnCSS` `doNotSaveAsSingleFile` `doNotShadeFormData`
`doNotSuppressBlankLines` `doNotTrackFormatting` `doNotTrackMoves` `doNotUseLongFileNames` `doNotUseMarginsForDrawingGridOrigin` `doNotValidateAgainstSchema` `docDefaults` `docGrid` `docPart` `docPartBody` `docPartCategory` `docPartGallery`
`docPartList` `docPartObj` `docPartPr` `docPartUnique` `docParts` `docVar` `docVars` `document` `documentProtection` `documentType` `drawing` `drawingGridHorizontalOrigin`
`drawingGridHorizontalSpacing` `drawingGridVerticalOrigin` `drawingGridVerticalSpacing` `dropDownList` `dstrike` `dynamicAddress` `eastAsianLayout` `effect` `em` `embedBold` `embedBoldItalic` `embedItalic`
`embedRegular` `embedSystemFonts` `embedTrueTypeFonts` `emboss` `enabled` `encoding` `end` `endnote` `endnotePr` `endnoteRef` `endnoteReference` `endnotes`
`entryMacro` `equation` `evenAndOddHeaders` `exitMacro` `fHdr` `family` `ffData` `fieldMapData` `fitText` `flatBorders` `fldChar` `fldSimple`
`font` `fonts` `footerReference` `footnote` `footnotePr` `footnoteRef` `footnoteReference` `footnotes` `forceUpgrade` `formProt` `format` `formsDesign`
`frame` `frameLayout` `framePr` `frameset` `framesetSplitbar` `ftr` `gallery` `glossaryDocument` `gridAfter` `gridBefore` `gridCol` `gridSpan`
`group` `guid` `gutterAtTop` `hdr` `header` `headerReference` `headerSource` `headers` `helpText` `hidden` `hideGrammaticalErrors` `hideMark`
`hideSpellingErrors` `highlight` `hps` `hpsBaseText` `hpsRaise` `hyperlink` `hyphenationZone` `i` `iCs` `id` `ignoreMixedContent` `ilvl`
`imprint` `ind` `ins` `insideH` `insideV` `instrText` `isLgl` `jc` `keepLines` `keepNext` `kern` `kinsoku`
`label` `lang` `lastRenderedPageBreak` `latentStyles` `left` `lid` `link` `linkStyles` `linkToQuery` `linkedToFile` `listEntry` `listItem`
`listSeparator` `lnNumType` `lock` `locked` `longDesc` `lsdException` `lvl` `lvlJc` `lvlOverride` `lvlPicBulletId` `lvlRestart` `lvlText`
`mailAsAttachment` `mailMerge` `mailSubject` `mainDocumentType` `mappedName` `marBottom` `marH` `marLeft` `marRight` `marTop` `marW` `matchSrc`
`maxLength` `mirrorIndents` `mirrorMargins` `monthLong` `monthShort` `moveFrom` `moveFromRangeEnd` `moveFromRangeStart` `moveTo` `moveToRangeEnd` `moveToRangeStart` `movie`
`multiLevelType` `name` `next` `noBorder` `noBreakHyphen` `noEndnote` `noLineBreaksAfter` `noLineBreaksBefore` `noProof` `noPunctuationKerning` `noResizeAllowed` `noWrap`
`notTrueType` `nsid` `num` `numFmt` `numId` `numIdMacAtCleanup` `numPicBullet` `numPr` `numRestart` `numStart` `numStyleLink` `numbering`
`oMath` `object` `objectEmbed` `objectLink` `odso` `optimizeForBrowser` `outline` `outlineLvl` `overflowPunct` `p` `pBdr` `pPr`
`pPrChange` `pPrDefault` `pStyle` `pageBreakBefore` `panose1` `paperSrc` `permEnd` `permStart` `personal` `personalCompose` `personalReply` `pgBorders`
`pgMar` `pgNum` `pgNumType` `pgSz` `picture` `pitch` `pixelsPerInch` `placeholder` `pos` `position` `printFormsData` `printFractionalCharacterWidth`
`printPostScriptOverText` `printTwoOnOne` `printerSettings` `proofErr` `proofState` `ptab` `qFormat` `query` `r` `rFonts` `rPr` `rPrChange`
`rPrDefault` `rStyle` `readModeInkLockDown` `recipientData` `recipients` `removeDateAndTime` `removePersonalInformation` `result` `revisionView` `richText` `right` `rsid`
`rsidRoot` `rsids` `rt` `rtl` `rtlGutter` `ruby` `rubyAlign` `rubyBase` `rubyPr` `saveFormsData` `saveInvalidXml` `savePreviewPicture`
`saveSmartTagsAsXml` `saveSubsetFonts` `saveThroughXslt` `saveXmlDataOnly` `scrollbar` `sdt` `sdtContent` `sdtEndPr` `sdtPr` `sectPr` `sectPrChange` `semiHidden`
`separator` `settings` `shadow` `shd` `showEnvelope` `showXMLTags` `showingPlcHdr` `sig` `size` `sizeAuto` `smallCaps` `smartTag`
`smartTagPr` `smartTagType` `snapToGrid` `softHyphen` `sourceFileName` `spaceForUL` `spacing` `specVanish` `src` `start` `startOverride` `statusText`
`storeMappedDataAs` `strictFirstAndLastChars` `strike` `style` `styleLink` `styleLockQFSet` `styleLockTheme` `stylePaneFormatFilter` `stylePaneSortMethod` `styles` `subDoc` `suff`
`summaryLength` `suppressAutoHyphens` `suppressLineNumbers` `suppressOverlap` `sym` `sz` `szCs` `t` `tab` `tabIndex` `table` `tabs`
`tag` `targetScreenSz` `tbl` `tblBorders` `tblCaption` `tblCellMar` `tblCellSpacing` `tblDescription` `tblGrid` `tblGridChange` `tblHeader` `tblInd`
`tblLayout` `tblLook` `tblOverlap` `tblPr` `tblPrChange` `tblPrEx` `tblPrExChange` `tblStyle` `tblStyleColBandSize` `tblStylePr` `tblStyleRowBandSize` `tblW`
`tblpPr` `tc` `tcBorders` `tcFitText` `tcMar` `tcPr` `tcPrChange` `tcW` `temporary` `text` `textAlignment` `textDirection`
`textInput` `textboxTightWrap` `themeFontLang` `title` `titlePg` `tl2br` `tmpl` `top` `topLinePunct` `tr` `tr2bl` `trHeight`
`trPr` `trPrChange` `trackRevisions` `type` `types` `u` `udl` `uiPriority` `ulTrailSpace` `unhideWhenUsed` `uniqueTag` `updateFields`
`useXSLTWhenSaving` `vAlign` `vMerge` `vanish` `vertAlign` `view` `viewMergedData` `w` `wAfter` `wBefore` `webHidden` `webSettings`
`widowControl` `wordWrap` `writeProtection` `yearLong` `yearShort` `zoom`

### m (math) — `trans/shared-math.xsd`（124 个元素名）

`acc` `accPr` `aln` `alnScr` `argPr` `argSz` `bar` `barPr` `baseJc` `begChr` `borderBox` `borderBoxPr`
`box` `boxPr` `brk` `brkBin` `brkBinSub` `cGp` `cGpRule` `cSp` `chr` `count` `ctrlPr` `d`
`dPr` `defJc` `deg` `degHide` `den` `diff` `dispDef` `e` `endChr` `eqArr` `eqArrPr` `f`
`fName` `fPr` `func` `funcPr` `groupChr` `groupChrPr` `grow` `hideBot` `hideLeft` `hideRight` `hideTop` `intLim`
`interSp` `intraSp` `jc` `lMargin` `lim` `limLoc` `limLow` `limLowPr` `limUpp` `limUppPr` `lit` `m`
`mPr` `mathFont` `mathPr` `maxDist` `mc` `mcJc` `mcPr` `mcs` `mr` `nary` `naryLim` `naryPr`
`noBreak` `nor` `num` `oMath` `oMathPara` `oMathParaPr` `objDist` `opEmu` `phant` `phantPr` `plcHide` `pos`
`postSp` `preSp` `r` `rMargin` `rPr` `rSp` `rSpRule` `rad` `radPr` `sPre` `sPrePr` `sSub`
`sSubPr` `sSubSup` `sSubSupPr` `sSup` `sSupPr` `scr` `sepChr` `show` `shp` `smallFrac` `strikeBLTR` `strikeH`
`strikeTLBR` `strikeV` `sty` `sub` `subHide` `sup` `supHide` `t` `transp` `type` `vertJc` `wrapIndent`
`wrapRight` `zeroAsc` `zeroDesc` `zeroWid`

### a (DrawingML main) — `trans/dml-main.xsd`（321 个元素名）

`accent1` `accent2` `accent3` `accent4` `accent5` `accent6` `ahLst` `ahPolar` `ahXY` `alpha` `alphaBiLevel` `alphaCeiling`
`alphaFloor` `alphaInv` `alphaMod` `alphaModFix` `alphaOff` `alphaOutset` `alphaRepl` `anchor` `arcTo` `audioCd` `audioFile` `avLst`
`backdrop` `band1H` `band1V` `band2H` `band2V` `bevel` `bevelB` `bevelT` `bgClr` `bgFillStyleLst` `biLevel` `bldChart`
`bldDgm` `blend` `blip` `blipFill` `blue` `blueMod` `blueOff` `blur` `bodyPr` `bottom` `br` `buAutoNum`
`buBlip` `buChar` `buClr` `buClrTx` `buFont` `buFontTx` `buNone` `buSzPct` `buSzPts` `buSzTx` `cNvCxnSpPr` `cNvGraphicFramePr`
`cNvGrpSpPr` `cNvPicPr` `cNvPr` `cNvSpPr` `camera` `cell3D` `chExt` `chOff` `chart` `close` `clrChange` `clrFrom`
`clrMap` `clrRepl` `clrScheme` `clrTo` `comp` `cont` `contourClr` `cpLocks` `cs` `cubicBezTo` `custClr` `custClrLst`
`custDash` `custGeom` `cxn` `cxnLst` `cxnSp` `cxnSpLocks` `defPPr` `defRPr` `dgm` `dk1` `dk2` `ds`
`duotone` `ea` `effect` `effectDag` `effectLst` `effectRef` `effectStyle` `effectStyleLst` `end` `endCxn` `endParaRPr` `ext`
`extLst` `extraClrScheme` `extraClrSchemeLst` `extrusionClr` `fgClr` `fill` `fillOverlay` `fillRect` `fillRef` `fillStyleLst` `fillToRect` `firstCol`
`firstRow` `flatTx` `fld` `fmtScheme` `folHlink` `font` `fontRef` `fontScheme` `gamma` `gd` `gdLst` `glow`
`gradFill` `graphic` `graphicData` `graphicFrame` `graphicFrameLocks` `gray` `grayscl` `green` `greenMod` `greenOff` `gridCol` `grpFill`
`grpSp` `grpSpLocks` `grpSpPr` `gs` `gsLst` `headEnd` `header` `headers` `highlight` `hlink` `hlinkClick` `hlinkHover`
`hlinkMouseOver` `hsl` `hslClr` `hue` `hueMod` `hueOff` `innerShdw` `insideH` `insideV` `inv` `invGamma` `lastCol`
`lastRow` `latin` `left` `lightRig` `lin` `ln` `lnB` `lnBlToTr` `lnDef` `lnL` `lnR` `lnRef`
`lnSpc` `lnStyleLst` `lnT` `lnTlToBr` `lnTo` `lstStyle` `lt1` `lt2` `lum` `lumMod` `lumOff` `lvl1pPr`
`lvl2pPr` `lvl3pPr` `lvl4pPr` `lvl5pPr` `lvl6pPr` `lvl7pPr` `lvl8pPr` `lvl9pPr` `majorFont` `masterClrMapping` `minorFont` `miter`
`moveTo` `neCell` `noAutofit` `noFill` `norm` `normAutofit` `nvCxnSpPr` `nvGraphicFramePr` `nvGrpSpPr` `nvPicPr` `nvSpPr` `nwCell`
`objectDefaults` `off` `outerShdw` `overrideClrMapping` `p` `pPr` `path` `pathLst` `pattFill` `pic` `picLocks` `pos`
`prstClr` `prstDash` `prstGeom` `prstShdw` `prstTxWarp` `pt` `quadBezTo` `quickTimeFile` `r` `rPr` `rect` `red`
`redMod` `redOff` `reflection` `relOff` `right` `rot` `round` `rtl` `sat` `satMod` `satOff` `scene3d`
`schemeClr` `scrgbClr` `seCell` `shade` `snd` `softEdge` `solidFill` `sp` `sp3d` `spAutoFit` `spDef` `spLocks`
`spPr` `spcAft` `spcBef` `spcPct` `spcPts` `srcRect` `srgbClr` `st` `stCxn` `stretch` `style` `swCell`
`sx` `sy` `sym` `sysClr` `t` `tab` `tabLst` `tableStyle` `tableStyleId` `tailEnd` `tbl` `tblBg`
`tblGrid` `tblPr` `tblStyle` `tblStyleLst` `tc` `tcBdr` `tcPr` `tcStyle` `tcTxStyle` `theme` `themeElements` `themeManager`
`themeOverride` `tile` `tileRect` `tint` `tl2br` `top` `tr` `tr2bl` `txBody` `txDef` `txSp` `uFill`
`uFillTx` `uLn` `uLnTx` `up` `useSpRect` `videoFile` `wavAudioFile` `wholeTbl` `xfrm`

### wp — `trans/dml-wordprocessingDrawing.xsd`（43 个元素名）

`align` `anchor` `bg` `bodyPr` `cNvCnPr` `cNvContentPartPr` `cNvFrPr` `cNvGraphicFramePr` `cNvGrpSpPr` `cNvPr` `cNvSpPr` `contentPart`
`docPr` `effectExtent` `extLst` `extent` `graphicFrame` `grpSp` `grpSpPr` `inline` `lineTo` `linkedTxbx` `nvContentPartPr` `posOffset`
`positionH` `positionV` `simplePos` `spPr` `start` `style` `txbx` `txbxContent` `wgp` `whole` `wpc` `wrapNone`
`wrapPolygon` `wrapSquare` `wrapThrough` `wrapTight` `wrapTopAndBottom` `wsp` `xfrm`

### pic — `trans/dml-picture.xsd`（6 个元素名）

`blipFill` `cNvPicPr` `cNvPr` `nvPicPr` `pic` `spPr`

### c (chart) — `trans/dml-chart.xsd`（221 个元素名）

`applyToEnd` `applyToFront` `applyToSides` `area3DChart` `areaChart` `auto` `autoTitleDeleted` `autoUpdate` `axId` `axPos` `backWall` `backward`
`bandFmt` `bandFmts` `bar3DChart` `barChart` `barDir` `baseTimeUnit` `bubble3D` `bubbleChart` `bubbleScale` `bubbleSize` `builtInUnit` `cat`
`catAx` `chart` `chartObject` `chartSpace` `clrMapOvr` `crossAx` `crossBetween` `crosses` `crossesAt` `custSplit` `custUnit` `dLbl`
`dLblPos` `dLbls` `dPt` `dTable` `data` `date1904` `dateAx` `delete` `depthPercent` `dispBlanksAs` `dispEq` `dispRSqr`
`dispUnits` `dispUnitsLbl` `doughnutChart` `downBars` `dropLines` `errBarType` `errBars` `errDir` `errValType` `evenFooter` `evenHeader` `explosion`
`ext` `extLst` `externalData` `f` `firstFooter` `firstHeader` `firstSliceAng` `floor` `fmtId` `formatCode` `formatting` `forward`
`gapDepth` `gapWidth` `grouping` `h` `hMode` `hPercent` `headerFooter` `hiLowLines` `holeSize` `idx` `intercept` `invertIfNegative`
`lang` `layout` `layoutTarget` `lblAlgn` `lblOffset` `leaderLines` `legacyDrawingHF` `legend` `legendEntry` `legendPos` `line3DChart` `lineChart`
`logBase` `lvl` `majorGridlines` `majorTickMark` `majorTimeUnit` `majorUnit` `manualLayout` `marker` `max` `min` `minorGridlines` `minorTickMark`
`minorTimeUnit` `minorUnit` `minus` `multiLvlStrCache` `multiLvlStrRef` `name` `noEndCap` `noMultiLvlLbl` `numCache` `numFmt` `numLit` `numRef`
`oddFooter` `oddHeader` `ofPieChart` `ofPieType` `order` `orientation` `overlap` `overlay` `pageMargins` `pageSetup` `period` `perspective`
`pictureFormat` `pictureOptions` `pictureStackUnit` `pie3DChart` `pieChart` `pivotFmt` `pivotFmts` `pivotSource` `plotArea` `plotVisOnly` `plus` `printSettings`
`protection` `pt` `ptCount` `rAngAx` `radarChart` `radarStyle` `rich` `rotX` `rotY` `roundedCorners` `scaling` `scatterChart`
`scatterStyle` `secondPiePt` `secondPieSize` `selection` `separator` `ser` `serAx` `serLines` `shape` `showBubbleSize` `showCatName` `showDLblsOverMax`
`showHorzBorder` `showKeys` `showLeaderLines` `showLegendKey` `showNegBubbles` `showOutline` `showPercent` `showSerName` `showVal` `showVertBorder` `sideWall` `size`
`sizeRepresents` `smooth` `spPr` `splitPos` `splitType` `stockChart` `strCache` `strLit` `strRef` `style` `surface3DChart` `surfaceChart`
`symbol` `thickness` `tickLblPos` `tickLblSkip` `tickMarkSkip` `title` `trendline` `trendlineLbl` `trendlineType` `tx` `txPr` `upBars`
`upDownBars` `userInterface` `userShapes` `v` `val` `valAx` `varyColors` `view3D` `w` `wMode` `wireframe` `x`
`xMode` `xVal` `y` `yMode` `yVal`

### dgm (diagram) — `trans/dml-diagram.xsd`（65 个元素名）

`adj` `adjLst` `alg` `animLvl` `animOne` `bg` `bulletEnabled` `cat` `catLst` `chMax` `chPref` `choose`
`clrData` `colorsDef` `colorsDefHdr` `colorsDefHdrLst` `constr` `constrLst` `cxn` `cxnLst` `dataModel` `desc` `dir` `effectClrLst`
`else` `extLst` `fillClrLst` `forEach` `hierBranch` `if` `layoutDef` `layoutDefHdr` `layoutDefHdrLst` `layoutNode` `linClrLst` `orgChart`
`param` `prSet` `presLayoutVars` `presOf` `pt` `ptLst` `relIds` `resizeHandles` `rule` `ruleLst` `sampData` `scene3d`
`shape` `sp3d` `spPr` `style` `styleData` `styleDef` `styleDefHdr` `styleDefHdrLst` `styleLbl` `t` `title` `txEffectClrLst`
`txFillClrLst` `txLinClrLst` `txPr` `varLst` `whole`

### lc — `trans/dml-lockedCanvas.xsd`（1 个元素名）

`lockedCanvas`

### v (VML) — `trans/vml-main.xsd`（23 个元素名）

`arc` `background` `curve` `f` `fill` `formulas` `group` `h` `handles` `image` `imagedata` `line`
`oval` `path` `polyline` `rect` `roundrect` `shadow` `shape` `shapetype` `stroke` `textbox` `textpath`

### o (VML office) — `trans/vml-officeDrawing.xsd`（32 个元素名）

`FieldCodes` `LinkType` `LockedField` `OLEObject` `bottom` `callout` `clippath` `colormenu` `colormru` `column` `complex` `diagram`
`entry` `equationxml` `extrusion` `fill` `idmap` `ink` `left` `lock` `proxy` `r` `regrouptable` `rel`
`relationtable` `right` `rules` `shapedefaults` `shapelayout` `signatureline` `skew` `top`

### w10 (VML word) — `trans/vml-wordprocessingDrawing.xsd`（6 个元素名）

`anchorlock` `borderbottom` `borderleft` `borderright` `bordertop` `wrap`

### r (relationships) — `trans/shared-relationshipReference.xsd`（0 个元素名）



### ep — `trans/shared-documentPropertiesExtended.xsd`（28 个元素名）

`AppVersion` `Application` `Characters` `CharactersWithSpaces` `Company` `DigSig` `DocSecurity` `HLinks` `HeadingPairs` `HiddenSlides` `HyperlinkBase` `HyperlinksChanged`
`Lines` `LinksUpToDate` `MMClips` `Manager` `Notes` `Pages` `Paragraphs` `PresentationFormat` `Properties` `ScaleCrop` `SharedDoc` `Slides`
`Template` `TitlesOfParts` `TotalTime` `Words`

### ctp — `trans/shared-documentPropertiesCustom.xsd`（2 个元素名）

`Properties` `property`

### vt — `trans/shared-documentPropertiesVariantTypes.xsd`（34 个元素名）

`array` `blob` `bool` `bstr` `clsid` `cy` `date` `decimal` `empty` `error` `filetime` `i1`
`i2` `i4` `i8` `int` `lpstr` `lpwstr` `null` `oblob` `ostorage` `ostream` `r4` `r8`
`storage` `stream` `ui1` `ui2` `ui4` `ui8` `uint` `variant` `vector` `vstream`

### ds — `trans/shared-customXmlDataProperties.xsd`（3 个元素名）

`datastoreItem` `schemaRef` `schemaRefs`

### b — `trans/shared-bibliography.xsd`（75 个元素名）

`AbbreviatedCaseNumber` `AlbumTitle` `Artist` `Author` `BookAuthor` `BookTitle` `BroadcastTitle` `Broadcaster` `CaseNumber` `ChapterNumber` `City` `Comments`
`Compiler` `Composer` `Conductor` `ConferenceName` `Corporate` `Counsel` `CountryRegion` `Court` `Day` `DayAccessed` `Department` `Director`
`Distributor` `Edition` `Editor` `First` `Guid` `Institution` `InternetSiteTitle` `Interviewee` `Interviewer` `Inventor` `Issue` `JournalName`
`LCID` `Last` `Medium` `Middle` `Month` `MonthAccessed` `NameList` `NumberVolumes` `Pages` `PatentNumber` `Performer` `PeriodicalTitle`
`Person` `ProducerName` `ProductionCompany` `PublicationTitle` `Publisher` `RecordingNumber` `RefOrder` `Reporter` `ShortTitle` `Source` `SourceType` `Sources`
`StandardNumber` `StateProvince` `Station` `Tag` `Theater` `ThesisType` `Title` `Translator` `Type` `URL` `Version` `Volume`
`Writer` `Year` `YearAccessed`

### ct (OPC) — `opc/opc-contentTypes.xsd`（3 个元素名）

`Default` `Override` `Types`

### pr (OPC) — `opc/opc-relationships.xsd`（2 个元素名）

`Relationship` `Relationships`

### cp (OPC) — `opc/opc-coreProperties.xsd`（9 个元素名）

`category` `contentStatus` `coreProperties` `keywords` `lastModifiedBy` `lastPrinted` `revision` `value` `version`

### digSig (OPC) — `opc/opc-digSig.xsd`（5 个元素名）

`Format` `RelationshipReference` `RelationshipsGroupReference` `SignatureTime` `Value`

## 附录 C：Word 相关命名空间全量属性名索引

> 口径同附录 B；属性集合含 `xsd:attribute` 声明（全局+局部+attributeGroup 内）与 `ref` 的并集。注意：具体元素上可用的属性集合还要经 attributeGroup 展开（见第 12.4 节）；本表是命名空间级全量。

### w (Transitional) — `trans/wml.xsd`（274 个属性名）

`abstractNumId` `accent1` `accent2` `accent3` `accent4` `accent5` `accent6` `actualPg` `after` `afterAutospacing` `afterLines` `algIdExt`
`algIdExtSource` `algorithmName` `alignment` `all` `allStyles` `alternateStyleNames` `anchor` `anchorLock` `appName` `ascii` `asciiTheme` `author`
`before` `beforeAutospacing` `beforeLines` `bg1` `bg2` `bidi` `bottom` `bottomFromText` `caption` `chapNum` `chapSep` `chapStyle`
`char` `charSpace` `characterSet` `checkStyle` `clear` `clearFormatting` `code` `colFirst` `colLast` `color` `combine` `combineBrackets`
`comments` `conformance` `count` `countBy` `cryptAlgorithmClass` `cryptAlgorithmSid` `cryptAlgorithmType` `cryptProvider` `cryptProviderType` `cryptProviderTypeExt` `cryptProviderTypeExtSource` `cryptSpinCount`
`cs` `csb0` `csb1` `cstheme` `customMarkFollows` `customStyle` `customStyles` `date` `decorated` `defLockedState` `defQFormat` `defSemiHidden`
`defUIPriority` `defUnhideWhenUsed` `default` `directFormattingOnNumbering` `directFormattingOnParagraphs` `directFormattingOnRuns` `directFormattingOnTables` `dirty` `displacedByCustomXml` `display` `displayText` `distance`
`dllVersion` `docLocation` `drawAspect` `dropCap` `dxaOrig` `dyaOrig` `eastAsia` `eastAsiaTheme` `ed` `edGrp` `edit` `element`
`end` `endChars` `enforcement` `equalWidth` `evenHBand` `evenVBand` `fieldCodes` `fill` `first` `firstColumn` `firstLine` `firstLineChars`
`firstRow` `firstRowFirstColumn` `firstRowLastColumn` `fldCharType` `fldLock` `fmt` `followedHyperlink` `font` `fontKey` `fontSz` `footer` `format`
`formatting` `frame` `fullDate` `grammar` `gutter` `h` `hAnchor` `hAnsi` `hAnsiTheme` `hRule` `hSpace` `hanging`
`hangingChars` `hash` `hashValue` `header` `heading` `headingStyles` `hint` `history` `horzAnchor` `hyperlink` `id` `ilvl`
`initials` `inkAnnotations` `insDel` `instr` `lang` `lastColumn` `lastRow` `lastRowFirstColumn` `lastRowLastColumn` `lastValue` `latentStyles` `leader`
`left` `leftChars` `leftFromText` `legacy` `legacyIndent` `legacySpace` `line` `linePitch` `lineRule` `lines` `locked` `lockedField`
`markup` `multiLine` `name` `namespaceuri` `nlCheck` `noHBand` `noLabel` `noVBand` `null` `num` `numFmt` `numId`
`numPicBulletId` `numberingStyles` `oddHBand` `oddVBand` `offsetFrom` `orient` `original` `other` `percent` `pos` `prefixMappings` `progId`
`qFormat` `recommended` `relativeTo` `restart` `right` `rightChars` `rightFromText` `rsidDel` `rsidP` `rsidR` `rsidRDefault` `rsidRPr`
`rsidSect` `rsidTr` `salt` `saltValue` `semiHidden` `sep` `shadow` `shapeId` `shapeid` `solutionID` `space` `spelling`
`spinCount` `start` `startChars` `storeItemID` `styleId` `stylesInUse` `subsetted` `sz` `t1` `t2` `tableStyles` `target`
`tblpX` `tblpXSpec` `tblpY` `tblpYSpec` `tentative` `tgtFrame` `themeColor` `themeFill` `themeFillShade` `themeFillTint` `themeShade` `themeTint`
`tooltip` `top` `top3HeadingStyles` `topFromText` `tplc` `type` `uiPriority` `unhideWhenUsed` `updateMode` `uri` `url` `usb0`
`usb1` `usb2` `usb3` `vAnchor` `vMerge` `vMergeOrig` `vSpace` `val` `value` `vendorID` `vert` `vertAnchor`
`vertCompress` `visibleStyles` `w` `wrap` `x` `xAlign` `xpath` `y` `yAlign` `zOrder`

### w (Strict) — `strict/wml.xsd`（256 个属性名）

`abstractNumId` `accent1` `accent2` `accent3` `accent4` `accent5` `accent6` `actualPg` `after` `afterAutospacing` `afterLines` `algorithmName`
`alignment` `all` `allStyles` `alternateStyleNames` `anchor` `anchorLock` `appName` `ascii` `asciiTheme` `author` `before` `beforeAutospacing`
`beforeLines` `bg1` `bg2` `bidi` `bottom` `bottomFromText` `caption` `chapNum` `chapSep` `chapStyle` `char` `charSpace`
`characterSet` `checkStyle` `clear` `clearFormatting` `code` `colFirst` `colLast` `color` `combine` `combineBrackets` `comments` `conformance`
`count` `countBy` `cs` `csb0` `csb1` `cstheme` `customMarkFollows` `customStyle` `customStyles` `date` `decorated` `defLockedState`
`defQFormat` `defSemiHidden` `defUIPriority` `defUnhideWhenUsed` `default` `directFormattingOnNumbering` `directFormattingOnParagraphs` `directFormattingOnRuns` `directFormattingOnTables` `dirty` `displacedByCustomXml` `display`
`displayText` `distance` `dllVersion` `docLocation` `drawAspect` `dropCap` `dxaOrig` `dyaOrig` `eastAsia` `eastAsiaTheme` `ed` `edGrp`
`edit` `element` `end` `endChars` `enforcement` `equalWidth` `evenHBand` `evenVBand` `fieldCodes` `fill` `first` `firstColumn`
`firstLine` `firstLineChars` `firstRow` `firstRowFirstColumn` `firstRowLastColumn` `fldCharType` `fldLock` `fmt` `followedHyperlink` `font` `fontKey` `fontSz`
`footer` `format` `formatting` `frame` `fullDate` `grammar` `gutter` `h` `hAnchor` `hAnsi` `hAnsiTheme` `hRule`
`hSpace` `hanging` `hangingChars` `hashValue` `header` `heading` `headingStyles` `hint` `history` `horzAnchor` `hyperlink` `id`
`ilvl` `initials` `inkAnnotations` `insDel` `instr` `lang` `lastColumn` `lastRow` `lastRowFirstColumn` `lastRowLastColumn` `lastValue` `latentStyles`
`leader` `left` `leftFromText` `line` `linePitch` `lineRule` `lines` `locked` `lockedField` `markup` `multiLine` `name`
`namespaceuri` `nlCheck` `noHBand` `noLabel` `noVBand` `null` `num` `numFmt` `numId` `numPicBulletId` `numberingStyles` `oddHBand`
`oddVBand` `offsetFrom` `orient` `other` `percent` `pos` `prefixMappings` `progId` `qFormat` `recommended` `relativeTo` `restart`
`right` `rightFromText` `rsidDel` `rsidP` `rsidR` `rsidRDefault` `rsidRPr` `rsidSect` `rsidTr` `saltValue` `semiHidden` `sep`
`shadow` `shapeId` `shapeid` `solutionID` `space` `spelling` `spinCount` `start` `startChars` `storeItemID` `styleId` `stylesInUse`
`subsetted` `sz` `t1` `t2` `tableStyles` `target` `tblpX` `tblpXSpec` `tblpY` `tblpYSpec` `tentative` `tgtFrame`
`themeColor` `themeFill` `themeFillShade` `themeFillTint` `themeShade` `themeTint` `tooltip` `top` `top3HeadingStyles` `topFromText` `tplc` `type`
`uiPriority` `unhideWhenUsed` `updateMode` `uri` `url` `usb0` `usb1` `usb2` `usb3` `vAnchor` `vMerge` `vMergeOrig`
`vSpace` `val` `value` `vendorID` `vert` `vertAnchor` `vertCompress` `visibleStyles` `w` `wrap` `x` `xAlign`
`xpath` `y` `yAlign` `zOrder`

### m (math) — `trans/shared-math.xsd`（2 个属性名）

`alnAt` `val`

### a (DrawingML main) — `trans/dml-main.xsd`（215 个属性名）

`a` `accent1` `accent2` `accent3` `accent4` `accent5` `accent6` `action` `algn` `altLang` `amt` `anchor`
`anchorCtr` `ang` `animBg` `b` `bIns` `bandCol` `bandRow` `baseline` `bg1` `bg2` `bld` `bldStep`
`blend` `blurRad` `bmk` `bright` `bwMode` `cap` `categoryIdx` `char` `charset` `cmpd` `compatLnSpc` `contentType`
`contourW` `contrast` `cstate` `cx` `cy` `d` `def` `defTabSz` `descr` `dir` `dirty` `dist`
`dpi` `dx` `dy` `dz` `eaLnBrk` `endA` `endPos` `endSnd` `err` `extrusionH` `extrusionOk` `fadeDir`
`fill` `firstCol` `firstRow` `flip` `flipH` `flipV` `fmla` `folHlink` `fontAlgn` `fontScale` `forceAA` `fov`
`fromWordArt` `g` `gdRefAng` `gdRefR` `gdRefX` `gdRefY` `gridSpan` `grow` `h` `hMerge` `hR` `hangingPunct`
`hidden` `highlightClick` `history` `hlink` `horzOverflow` `hue` `i` `id` `idx` `indent` `invalidUrl` `isComment`
`kern` `kumimoji` `kx` `ky` `l` `lIns` `lang` `lastClr` `lastCol` `lastRow` `lat` `latinLnBrk`
`len` `lim` `lnSpcReduction` `lon` `lum` `lvl` `marB` `marL` `marR` `marT` `maxAng` `maxR`
`maxX` `maxY` `minAng` `minR` `minX` `minY` `n` `name` `noAdjustHandles` `noChangeArrowheads` `noChangeAspect` `noChangeShapeType`
`noCrop` `noDrilldown` `noEditPoints` `noGrp` `noMove` `noProof` `noResize` `noRot` `noSelect` `noTextEdit` `noUngrp` `normalizeH`
`numCol` `panose` `path` `pitchFamily` `pos` `preferRelativeResize` `prst` `prstMaterial` `r` `rIns` `rad` `ref`
`rev` `rig` `rot` `rotWithShape` `rowSpan` `rtl` `rtlCol` `sat` `scaled` `script` `seriesIdx` `smtClean`
`smtId` `sp` `spc` `spcCol` `spcFirstLastPara` `stA` `stAng` `stPos` `startAt` `strike` `stroke` `styleId`
`styleName` `swAng` `sx` `sy` `sz` `t` `tIns` `tgtFrame` `thresh` `time` `title` `tooltip`
`track` `tx` `tx1` `tx2` `txBox` `ty` `type` `typeface` `u` `upright` `uri` `useA`
`vMerge` `val` `vert` `vertOverflow` `w` `wR` `wrap` `x` `y` `z` `zoom`

### wp — `trans/dml-wordprocessingDrawing.xsd`（22 个属性名）

`allowOverlap` `b` `behindDoc` `bwMode` `distB` `distL` `distR` `distT` `edited` `hidden` `id` `l`
`layoutInCell` `locked` `normalEastAsianFlow` `r` `relativeFrom` `relativeHeight` `seq` `simplePos` `t` `wrapText`

### pic — `trans/dml-picture.xsd`（0 个属性名）



### c (chart) — `trans/dml-chart.xsd`（25 个属性名）

`alignWithMargins` `b` `blackAndWhite` `copies` `differentFirst` `differentOddEven` `draft` `firstPageNumber` `footer` `formatCode` `header` `horizontalDpi`
`idx` `l` `orientation` `paperHeight` `paperSize` `paperWidth` `r` `sourceLinked` `t` `uri` `useFirstPageNumber` `val`
`verticalDpi`

### dgm (diagram) — `trans/dml-diagram.xsd`（77 个属性名）

`arg` `axis` `blipPhldr` `chOrder` `cnt` `coherent3DOff` `csCatId` `csTypeId` `custAng` `custFlipHor` `custFlipVert` `custLinFactNeighborX`
`custLinFactNeighborY` `custLinFactX` `custLinFactY` `custRadScaleInc` `custRadScaleRad` `custScaleX` `custScaleY` `custSzX` `custSzY` `custT` `cxnId` `defStyle`
`destId` `destOrd` `fact` `for` `forName` `func` `hideGeom` `hideLastTrans` `hueDir` `idx` `lang` `lkTxEntry`
`loCatId` `loTypeId` `max` `meth` `minVer` `modelId` `moveWith` `name` `op` `parTransId` `phldr` `phldrT`
`presAssocID` `presId` `presName` `presStyleCnt` `presStyleIdx` `presStyleLbl` `pri` `ptType` `qsCatId` `qsTypeId` `ref` `refFor`
`refForName` `refPtType` `refType` `resId` `rev` `rot` `sibTransId` `srcId` `srcOrd` `st` `step` `styleLbl`
`type` `uniqueId` `useDef` `val` `zOrderOff`

### lc — `trans/dml-lockedCanvas.xsd`（0 个属性名）



### v (VML) — `trans/vml-main.xsd`（106 个属性名）

`adj` `alignshape` `alt` `angle` `arcsize` `arrowok` `aspect` `bilevel` `blacklevel` `chromakey` `class` `color`
`color2` `colors` `control1` `control2` `coordorigin` `coordsize` `cropbottom` `cropleft` `cropright` `croptop` `dashstyle` `editas`
`embosscolor` `endAngle` `endarrow` `endarrowlength` `endarrowwidth` `endcap` `eqn` `equationxml` `ext` `fillcolor` `filled` `fillok`
`filltype` `fitpath` `fitshape` `focus` `focusposition` `focussize` `from` `gain` `gamma` `gradientshapeok` `grayscale` `href`
`id` `imagealignshape` `imageaspect` `imagesize` `inset` `insetpen` `insetpenok` `invx` `invy` `joinstyle` `limo` `linestyle`
`map` `matrix` `method` `miterlimit` `obscured` `offset` `offset2` `on` `opacity` `origin` `path` `points`
`polar` `position` `print` `radiusrange` `recolor` `recolortarget` `rotate` `shadowok` `size` `src` `startAngle` `startarrow`
`startarrowlength` `startarrowwidth` `string` `strokecolor` `stroked` `strokeok` `strokeweight` `style` `switch` `target` `textboxrect` `textpathok`
`title` `to` `trim` `type` `v` `weight` `wrapcoords` `xrange` `xscale` `yrange`

### o (VML office) — `trans/vml-officeDrawing.xsd`（181 个属性名）

`DrawAspect` `ObjectID` `ProgID` `ShapeID` `Type` `UpdateMode` `accentbar` `addlxml` `adjusthandles` `allowcomments` `allowincell` `allowoverlap`
`althref` `angle` `annotation` `aspectratio` `autoformat` `autolayout` `autorotationcenter` `backdepth` `borderbottomcolor` `borderleftcolor` `borderrightcolor` `bordertopcolor`
`brightness` `bullet` `button` `bwmode` `bwnormal` `bwpure` `clip` `cliptowrap` `color` `color2` `colormode` `colors`
`connectangles` `connectloc` `connectlocs` `connectortype` `connecttype` `constrainbounds` `contentType` `cropping` `dashstyle` `data` `detectmouseclick` `dgmbasetextscale`
`dgmfontsize` `dgmlayout` `dgmlayoutmru` `dgmnodekind` `dgmscalex` `dgmscaley` `dgmstyle` `diffusity` `distance` `doubleclicknotify` `drop` `dropauto`
`edge` `end` `endarrow` `endarrowlength` `endarrowwidth` `endcap` `extrusioncolor` `extrusionok` `facet` `fill` `fillcolor` `filltype`
`forcedash` `foredepth` `gap` `gfxdata` `grouping` `how` `hr` `hralign` `href` `hrnoshade` `hrpct` `hrstd`
`i` `id` `idcntr` `iddest` `idref` `idsrc` `imagealignshape` `imageaspect` `imagesize` `insetmode` `insetpen` `issignatureline`
`joinstyle` `length` `lengthspecified` `lightface` `lightharsh` `lightharsh2` `lightlevel` `lightlevel2` `lightposition` `lightposition2` `linestyle` `lockrotationcenter`
`master` `matrix` `metal` `minusx` `minusy` `miterlimit` `movie` `new` `offset` `old` `ole` `oleicon`
`oleid` `on` `oned` `opacity` `opacity2` `orientation` `orientationangle` `origin` `plane` `position` `preferrelative` `provid`
`regroupid` `relid` `render` `reverse` `rotation` `rotationangle` `rotationcenter` `selection` `shadowcolor` `shapetype` `shininess` `showsigndate`
`signinginstructions` `signinginstructionsset` `sigprovurl` `singleclick` `skewamt` `skewangle` `specularity` `spid` `spidmax` `spt` `src` `start`
`startarrow` `startarrowlength` `startarrowwidth` `stroke` `strokecolor` `style` `suggestedsigner` `suggestedsigner2` `suggestedsigneremail` `tablelimits` `tableproperties` `targetscreensize`
`text` `textborder` `title` `type` `ungrouping` `userdrawn` `userhidden` `v` `verticies` `viewpoint` `viewpointorigin` `weight`
`wrapcoords`

### w10 (VML word) — `trans/vml-wordprocessingDrawing.xsd`（6 个属性名）

`anchorx` `anchory` `shadow` `side` `type` `width`

### r (relationships) — `trans/shared-relationshipReference.xsd`（14 个属性名）

`blip` `bottomLeft` `bottomRight` `cs` `dm` `embed` `href` `id` `link` `lo` `pict` `qs`
`topLeft` `topRight`

### ep — `trans/shared-documentPropertiesExtended.xsd`（0 个属性名）



### ctp — `trans/shared-documentPropertiesCustom.xsd`（4 个属性名）

`fmtid` `linkTarget` `name` `pid`

### vt — `trans/shared-documentPropertiesVariantTypes.xsd`（5 个属性名）

`baseType` `lBounds` `size` `uBounds` `version`

### ds — `trans/shared-customXmlDataProperties.xsd`（2 个属性名）

`itemID` `uri`

### b — `trans/shared-bibliography.xsd`（3 个属性名）

`SelectedStyle` `StyleName` `URI`

### ct (OPC) — `opc/opc-contentTypes.xsd`（3 个属性名）

`ContentType` `Extension` `PartName`

### pr (OPC) — `opc/opc-relationships.xsd`（4 个属性名）

`Id` `Target` `TargetMode` `Type`

### cp (OPC) — `opc/opc-coreProperties.xsd`（0 个属性名）
（无）



### digSig (OPC) — `opc/opc-digSig.xsd`（2 个属性名）

`SourceId` `SourceType`

## 附录 D：MS-DOCX 扩展 schema 闭包统计

> 口径同第 12.2 节（文件内局部+全局声明名去重）。来源：[MS-DOCX 23.0 Appendix A 的 10 个 Full XML Schema 页面](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/d0a2e301-0ff7-4e9e-9bb7-ff47070dce0a)。

| 命名空间（`http://schemas.microsoft.com/office/…`） | 前缀 | 元素名 | 属性名 | 说明 |
|---|---|---|---|---|
| `word/2010/wordml` | `w14` | 32 | 14 | Word 2010 扩展（paraId/textId、rPr 效果扩展等） |
| `word/2012/wordml` | `w15` | 18 | 8 | Word 2013 扩展（docId、commentEx/commentsEx、person/people、repeatingSection 等） |
| `word/2015/wordml/symex` | `w16se` | 1 | 2 | 符号替换 |
| `word/2016/wordml/cid` | `w16cid` | 2 | 2 | commentsIds/commentId：批注 paraId/durableId 映射 |
| `word/2018/wordml` | `w16` | 1 | 1 | commentsExtensible 等结构使用的开放 ext/uri |
| `word/2018/wordml/cex` | `w16cex` | 3 | 3 | commentsExtensible/commentExtensible |
| `word/2020/wordml/sdtdatahash` | `w16sdtdh` | 0 | 1 | SDT 数据哈希 |
| `word/2023/wordml/word16du` | `w16du` | 0 | 1 | UTC 日期属性 dateUtc |
| `word/2024/wordml/sdtformatlock` | `w16sdtfl` | 0 | 1 | SDT 格式锁定 |
| `word/2026/wordml/cei` | `w16cei` | 2 | 1 | 批注实体信息（`commentEntityInfo`/`extLst`） |
| **合计**（未跨命名空间去重） | | **59** | **34** | |

## 附录 E：Word 包部件与内容类型速查表

> 内容类型列中，标准 OOXML 行可省略共同前缀 `application/vnd.openxmlformats-officedocument.`；以 `application/`、`text/`、`image/` 开头的值是完整 MIME。关系类型列的裸短名只用于速查，**Emitter 不得靠字符串拼接猜 URI**；Microsoft 扩展行给出完整 URI，其他精确 URI 以 Part 1/2 的部件约束为准。

| 部件（`/word/…`） | 内容类型后缀或完整 MIME | 关系类型短名或完整 URI | 根元素 |
|---|---|---|---|
| `document.xml` | `wordprocessingml.document.main+xml` | `officeDocument`（包级） | `w:document` |
| `document.xml`（`.docm` / `.dotm`） | `application/vnd.ms-word.document.macroEnabled.main+xml` / `application/vnd.ms-word.template.macroEnabledTemplate.main+xml` | `officeDocument`（包级） | `w:document` |
| `glossary/document.xml` | `wordprocessingml.document.glossary+xml` | `glossaryDocument` | `w:glossaryDocument` |
| `headerN.xml` / `footerN.xml` | `wordprocessingml.header+xml` / `footer+xml` | `header` / `footer` | `w:hdr` / `w:ftr` |
| `styles.xml` | `wordprocessingml.styles+xml` | `styles` | `w:styles` |
| `settings.xml` | `wordprocessingml.settings+xml` | `settings` | `w:settings` |
| `webSettings.xml` | `wordprocessingml.webSettings+xml` | `webSettings` | `w:webSettings` |
| `fontTable.xml` | `wordprocessingml.fontTable+xml` | `fontTable` | `w:fonts` |
| `numbering.xml` | `wordprocessingml.numbering+xml` | `numbering` | `w:numbering` |
| `footnotes.xml` / `endnotes.xml` | `wordprocessingml.footnotes+xml` / `endnotes+xml` | `footnotes` / `endnotes` | `w:footnotes` / `w:endnotes` |
| `comments.xml` | `wordprocessingml.comments+xml` | `comments` | `w:comments` |
| `commentsExtended.xml` | `wordprocessingml.commentsExtended+xml` | `http://schemas.microsoft.com/office/2011/relationships/commentsExtended` | `w15:commentsEx` |
| `commentsIds.xml` | `wordprocessingml.commentsIds+xml` | `http://schemas.microsoft.com/office/2016/09/relationships/commentsIds` | `w16cid:commentsIds` |
| `commentsExtensible.xml` | `wordprocessingml.commentsExtensible+xml` | `http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible` | `w16cex:commentsExtensible` |
| `people.xml` | `wordprocessingml.people+xml` | `http://schemas.microsoft.com/office/2011/relationships/people` | `w15:people` |
| `theme/themeN.xml` | `theme+xml` | `theme` | `a:theme` |
| `charts/chartN.xml` | `drawingml.chart+xml` | `chart` | `c:chartSpace` |
| `charts/chartExN.xml` | `application/vnd.ms-office.chartex+xml` | `http://schemas.microsoft.com/office/2014/relationships/chartEx` | `cx:chartSpace` |
| `diagrams/dataN.xml` / `layoutN.xml` / `quickStyleN.xml` / `colorsN.xml` / `drawingN.xml` | `drawingml.diagramData+xml` / `diagramLayout+xml` / `diagramStyle+xml` / `diagramColors+xml` / `diagramDrawing+xml` | `diagramData` / `diagramLayout` / `diagramQuickStyle` / `diagramColors` / `diagramDrawing` | `dgm:dataModel` 等 |
| `embeddings/oleObjectN.bin` | `oleObject`（`vnd.openxmlformats-officedocument.oleObject`） | `oleObject` | （二进制） |
| `embeddings/Microsoft_Excel_WorksheetN.xlsx` | `vnd.openxmlformats-officedocument.spreadsheetml.sheet`（内嵌包） | `package` | （二进制） |
| `activeX/activeX1.bin` + `activeX1.xml` | `vnd.ms-office.activeX` / `vnd.ms-office.activeX+xml` | `control` | （二进制/XML） |
| `vbaProject.bin` | `application/vnd.ms-office.vbaProject` | `http://schemas.microsoft.com/office/2006/relationships/vbaProject` | （CFB） |
| `vbaData.xml` | `application/vnd.ms-word.vbaData+xml` | `http://schemas.microsoft.com/office/2006/relationships/wordVbaData`（源为 `vbaProject.bin`） | `wne:vbaSuppData` |
| `afchunk/afchunkN.*` | `text/html` 等（altChunk 目标） | `aFChunk` | — |
| `msdata/recipients.dat` 或收件人 XML 部件 | `wordprocessingml.mailMergeRecipientData+xml` | `mailMergeRecipientData` | `w:recipients` |
| `printerSettings/printerSettingsN.bin` | `wordprocessingml.printerSettings` | `printerSettings` | （二进制） |
| `media/*` | `png`/`jpeg`/`gif`/`svg+xml` 等 | `image` / `media` | （二进制） |
| `customXml/itemN.xml` + `itemPropsN.xml` | `application/xml` + `application/vnd.openxmlformats-officedocument.customXmlProperties+xml` | `customXml` | 任意 XML / `ds:datastoreItem` |
| `docProps/core.xml` / `app.xml` / `custom.xml` | `opc.core-properties+xml` / `extended-properties+xml` / `custom-properties+xml` | `core-properties` / `extended-properties` / `custom-properties` | `cp:coreProperties` / `ep:Properties` / `ctp:Properties` |
| `docProps/thumbnail.*` | `image/jpeg` 等 | `thumbnail` | （二进制） |
| `_xmlsignatures/origin.sigs` + `sigN.xml` | `application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml` | `digital-signature/origin` / `digital-signature/signature` | `SignatureList` / `Signature`（Part 2） |

> 部件名带 `N` 的是“同类型多实例，编号递增”。Word 扩展部件（commentsExtended 等）与关系类型见 [MS-DOCX §2.1](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd)。
