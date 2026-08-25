# Rust 编码规范

> 状态：项目强制规范。本文约束生产代码、测试代码、过程宏与代码评审。
>
> 架构背景：[Word DSL / IR 分层架构](./dsl-ir-architecture.md) · [具体 IR 设计](./ir-model-design.md) · [DSL 语言设计](./dsl-language-design.md)

## 1. 适用范围与优先级

本文使用以下措辞：

- **必须**：违反即不能合并。
- **应该**：默认遵守；偏离时必须给出具体理由。
- **可以**：在满足前置条件时允许，不代表默认选择。

优先级从高到低：

1. 正确性与已声明的不变量；
2. 清晰、可维护的领域模型；
3. 明确的错误与边界；
4. 无多余分配、复制和计算；
5. 局部简洁；
6. 抽象复用。

不能为了“更通用”牺牲前三项，也不能用防御性样板掩盖模型问题。
本文采用 Rust 生态最佳实践，但不把通用清单机械套用到项目：每条规则必须服务于本项目的类型边界、编译流水线和维护成本。

## 2. 核心原则

### 2.1 类型表达事实

- 用 `struct` 表达具有共同不变量的数据。
- 用 `enum` 表达封闭状态集合；禁止用字符串、整数或多个布尔值模拟状态机。
- 用 newtype 区分底层表示相同但语义不同的值，例如 `NodeId`、`PartId`、`RelId`、`StyleId`、`Twips`。
- 非法状态应尽量不可构造。校验完成后返回已验证类型，不在每个后续阶段重复检查。
- `Option<T>` 只表示“合法地缺失”；错误、未知、未解析和不支持必须分别建模。
- `Default` 只用于确有唯一自然默认值的类型。不能用 `Default` 填补调用者遗漏的必填语义。

Rust API Guidelines 将 newtype、语义化参数类型和 builder 列为类型安全 API 的基本手段 [源 1][源 2]。

### 2.2 数据与行为同属一个模块

- 行为必须归属负责该不变量的 `struct`、`enum` 或 `trait`。
- 模块公开一个小接口，并隐藏表示、缓存、索引和转换细节。
- 不建立 `utils`、`helpers`、`common`、`misc` 等无领域含义的杂物模块。
- 不创建只为容纳静态方法的 `Utils`、`Manager`、`Service` 空壳类型；这只是自由函数的伪装。
- 跨模块传递 typed ID、句柄或领域值，不传魔法字符串和松散元组。

### 2.3 单向流水线

项目主路径保持：

```text
Source -> Lossless CST -> Surface AST -> Core AST -> HIR -> MIR -> LIR -> DOCX
```

每层：

- 只依赖同层和更低层的公开接口；
- 通过专有 lowering 类型进入下一层；
- 不反向读取上层内部状态；
- 不在 emitter 中补做语义推断、降级决策或错误修复；
- 不把同一个“万能上下文”传遍全项目。

## 3. crate 与模块组织

### 3.1 按职责切分

推荐的 crate / 模块边界：

```text
source     源文本、SourceSpan 与行列映射
syntax     lexer、lossless CST、parser 与 typed Surface AST
core       去糖后的 Core AST 与前端局部不变量
hir        名称解析后的文档意图
mir        Word 结构、story、section、范围与 capability 决策
lir        OPC 部件图、关系图、typed XML
emit       XML 与 ZIP 写出
schema     OOXML schema catalog 与词法转换
cli        命令行适配层
macros     可选的过程宏 crate
```

边界规则：

- `syntax` 不依赖 WordprocessingML QName，也不执行名称解析。
- `core` 不选择 Word 承载方式、OPC 部件或最终 `rId`。
- `hir`、`mir` 不依赖 ZIP 路径和最终 `rId`。
- `lir` 不依赖 DSL token、CST、Surface AST 或语法糖。
- `emit` 只序列化已验证 LIR。
- CLI 负责 I/O 装配；核心 crate 不读取环境变量、不打印、不退出进程。

### 3.2 可见性

- 默认私有；只在真实调用方需要时使用 `pub(crate)` 或 `pub`。
- public `struct` 的字段默认私有，通过构造器和只读方法维持不变量。
- 不做大面积 re-export，不用 glob import 构造隐式 prelude。
- 一个类型由拥有其不变量的模块导出；禁止同义包装和兼容别名。
- 删除旧接口并迁移所有调用方，不保留弃用 shim。

## 4. `struct`、`enum` 与 newtype

### 4.1 `struct` 是默认行为载体

适合 `struct` 的对象包括：

- `Parser<'src>`：持有 token/CST 构建状态；
- `Resolver<'db>`：持有模块图与符号表；
- `Lower<'db>`：持有本次 lowering 所需的只读依赖；
- `Validator<'schema>`：持有 schema catalog；
- `Emitter<W>`：持有 writer、命名空间表与确定性分配器；
- `Compiler<S, A>`：装配 source 与 asset 边界。

构造器规则：

- 简单且无歧义时使用 `new`。
- 转换构造使用 `from_*`、`try_from_*` 或标准 `From` / `TryFrom`。
- 构造参数很多时使用有领域名的 builder；不要创建十几个可选参数的 `new`。
- 构造器完成后对象必须满足其类型承诺；半初始化状态必须是独立类型。

### 4.2 `enum` 表达互斥状态

使用带数据的 variant：

```rust
pub enum Support<T> {
    Native(T),
    Lossy { value: T, reason: Loss },
    Opaque(OpaquePart),
    Unsupported(Feature),
}

pub struct Loss {
    message: String,
}

pub struct OpaquePart {
    part: PartId,
}

pub struct Feature {
    name: String,
}
```

禁止将上述状态拆成 `is_native: bool`、`is_lossy: bool`、`value: Option<T>`。封闭状态必须由穷尽 `match` 处理。

### 4.3 ID 与量纲

- arena 索引必须由不同 newtype 区分；禁止跨 arena 共用裸 `u32`。
- 长度、百分比、角度、颜色、日期、QName、关系 ID 使用专有类型。
- newtype 应只实现语义正确的 trait；不要因方便而给所有 ID 实现算术运算。
- `Copy` 仅用于复制成本小且复制不改变所有权语义的值。

## 5. trait 设计

### 5.1 应该使用 trait 的位置

优先在真实边界使用 trait：

- 源文件读取；
- 资产读取；
- package 存储；
- schema 查询；
- 诊断接收；
- 输出 writer；
- 可替换且至少有两个合理实现的策略。

trait 应由使用方所在模块定义，描述调用方真正需要的最小能力。

```rust
use std::path::Path;

pub trait SourceStore {
    type Error;

    fn load(&self, path: &Path) -> Result<Source, Self::Error>;
}

pub struct Source {
    text: String,
}

impl Source {
    pub fn new(text: String) -> Self {
        Self { text }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}
```

### 5.2 不应该使用 trait 的位置

- 只有一个实现且没有替换边界；
- 仅为 mock 内部细节；
- 封闭集合用 `enum` 更精确；
- 只是给一个 `struct` 的每个方法复制一份 trait；
- 只是隐藏一个简单类型，迫使调用方使用 `Box<dyn Trait>`；
- 尚未出现真实变化方向。

“多使用 trait”指在模块 seam 上提供深而小的接口，不是为每个类型制造同名 trait。

### 5.3 trait 形状

- 名称描述能力：`Load`、`Resolve`、`Validate`、`Emit`、`Store`；不使用 `IResolver`、`BaseEmitter`。
- 使用关联类型表达“每个实现选择一个固定类型”的关系。
- 使用类型参数表达“调用方每次可以选择不同类型”的关系。
- 默认方法只能编码普遍正确的行为，不能充当失败兜底。
- 公开 trait 若不承诺第三方实现，应 sealed；避免意外形成永久扩展面。
- 只有确需运行时异构集合或插件时才使用 `dyn Trait`；热路径和固定策略默认用泛型静态分发。
- 计划作为 trait object 使用时，设计阶段就检查 dyn compatibility。Rust Reference 对 receiver、泛型方法和关联项有明确限制 [源 3]。

## 6. 泛型与约束

泛型是允许并推荐的工具，但必须服务于真实类型变化。

### 6.1 适用场景

- writer：`Emitter<W: Write>`；
- 输入存储：`Compiler<S: SourceStore>`；
- arena：`Arena<T, I>`；
- 迭代器与借用视图；
- 编译期确定的 profile、策略或 schema provider；
- const generic 能在类型层明确固定容量或维度，且确实简化不变量时。

### 6.2 约束规则

- 只声明实现实际使用的最小 bounds。
- 复杂 bounds 使用 `where`，靠近受约束的 `impl` 或方法。
- 不在 `struct` 定义上重复可由 `impl` 局部表达的 bounds。
- 不随手添加 `Clone + Send + Sync + 'static`。
- 不为逃避一个清晰 `enum` 引入泛型状态爆炸。
- 不公开无法解释的五层嵌套泛型；在模块边界用有语义的包装类型收口。
- 泛型参数使用短且公认的名字：`T`、`I`、`W`、`S`；领域泛型可用 `Store`、`Schema`。生命周期用 `'a`、`'src`、`'db`。

Rust 支持类型、const 和生命周期参数；trait bounds 用于约束这些参数 [源 3][源 4]。是否使用泛型由 API 的变化方向决定，而不是由语法能力决定。

### 6.3 静态分发与动态分发

| 情况 | 默认选择 |
|---|---|
| 编译期已知实现、热路径 | 泛型 |
| 同一集合容纳不同实现 | `dyn Trait` |
| 状态集合封闭 | `enum` |
| 仅一个实现、无边界 | 具体类型 |
| 输出类型由实现唯一决定 | 关联类型 |
| 输出类型由调用者选择 | 类型参数 |

不进行“也许未来会替换”的抽象。

## 7. 禁止自由函数

### 7.1 生产代码规则

生产代码中的行为不得写成模块级自由函数。必须选择以下归属之一：

1. 有明确 receiver 的固有方法；
2. 由 trait 定义的能力方法；
3. 类型构造或转换的关联函数；
4. 只在一个方法内部使用的短闭包。

例如主入口使用：

```rust
pub struct Compiler<S> {
    sources: S,
}

impl<S> Compiler<S> {
    pub fn new(sources: S) -> Self {
        Self { sources }
    }
}

impl<S> Compiler<S>
where
    S: SourceStore,
{
    pub fn source(&self, path: &std::path::Path) -> Result<Source, S::Error> {
        self.sources.load(path)
    }
}
```

对应的项目命名形状：

- `Parser::parse`
- `Resolver::resolve`
- `Lower::lower`
- `Validator::validate`
- `Emitter::emit`
- `Package::write`

禁止：

- `parse_document(input: &str)` 之类的模块级入口；
- 把自由函数搬进 `Utils::parse_document(input: &str)`；
- 大量无状态 `Manager` 关联函数；
- 通过 extension trait 给无关外部类型塞入项目核心行为。

### 7.2 窄例外

以下是工具链要求的入口，不视为领域自由函数：

- 二进制 crate 的 `main`；
- Rust test harness 的 `#[test]` 入口；
- benchmark harness 入口；
- `proc-macro` crate 根部的过程宏入口。

这些入口必须只做装配或转发，真实行为仍归属 `struct` / `trait`。过程宏入口必须是 crate 根部的 `pub fn(TokenStream) -> TokenStream`，这是 Rust 编译器规定的 ABI 形状 [源 5]。

## 8. 宏规范

### 8.1 禁止项

- 禁止用 `macro_rules!`、函数式宏、属性宏或 derive 宏批量生成领域 `struct`。
- 禁止用宏从 XSD 批量制造数百个 OOXML Rust 类型。
- 禁止通过 token 拼接生成难以搜索、跳转和审查的 public API。
- 禁止以“减少重复”为由隐藏字段、variant、所有权或生命周期。
- 禁止宏同时生成类型、注册表、序列化和 fallback，使单个展开承担多个职责。

OOXML 长尾使用 schema catalog、typed value 和少量显式 LIR 类型表达；不建立“一元素一 Rust struct”的宏生成层。

### 8.2 允许的过程宏

可以编写过程宏，优先限定为：

- derive 已声明类型的 trait 实现；
- 生成 visitor、稳定 ID 元数据或诊断样板；
- 校验属性组合并给出编译期诊断；
- 生成不改变领域模型形状的重复实现。

过程宏必须：

- 位于独立 `proc-macro` crate；
- 输入和输出确定；不访问网络、环境变量或工作区任意文件；
- 保留输入 span，错误指向调用处；
- 使用绝对路径或受控 crate 路径，避免非卫生展开造成名称冲突；
- 不生成自由领域函数；
- 不批量生成 `struct`；
- 有 expansion/compile-fail 测试覆盖公开语法与错误。

Rust 过程宏在编译期消费并产生 token stream，且具有与编译器进程相同的文件和环境访问能力；其展开不是卫生的 [源 5]。因此必须保持小、纯、可审查。

### 8.3 标准 derive

`Debug`、`Clone`、`Copy`、`Eq`、`Ord`、`Hash` 等标准 derive 可以使用，但必须符合类型语义：

- 不因测试方便给大型 AST 派生 `Clone`；
- 不给含机密或巨量内容的类型自动暴露不合适的 `Debug`；
- 不给没有自然空值的类型派生 `Default`；
- 不用 derive 规避手写关键领域语义。

## 9. 错误与诊断

### 9.1 错误类型

- library API 返回具体 `Result<T, E>`。
- 错误 enum 按调用者可采取的动作区分 variant，不按底层库字符串分类。
- 解析、类型检查、capability、schema、OPC 和 I/O 错误保留所属阶段。
- 用户可修复问题产生带 source span 的 `Diagnostic`。
- I/O 边界保留原始错误为 source；不丢路径和操作。
- 核心库不打印错误，不调用 `process::exit`。

### 9.2 `panic`、`unwrap` 与断言

- 生产路径不得用 `unwrap`、无信息 `expect` 或 `panic` 处理用户输入、文件、OOXML 或 I/O。
- 构造后已由类型保证的不变量可以使用明确的内部断言，但不得作为正常控制流。
- `debug_assert!` 仅帮助发现开发期内部错误，不能承担发布构建的正确性。
- 测试可以使用 `unwrap` / `expect`，失败信息必须能定位被验证的契约。

### 9.3 边界校验一次

必须校验：

- DSL 文本进入 parser；
- 外部数据进入 typed data model；
- 资产进入 resource plane；
- round-trip DOCX 进入 OPC/LIR parser；
- unsafe XML 进入受限 escape hatch。

校验成功后生成可信类型。后续层使用这些类型，不重复“以防万一”地解析、范围检查和扫描同一数据。

## 10. 禁止兜底代码与冗余校验

### 10.1 禁止静默兜底

禁止：

- `unwrap_or_default()` 掩盖缺失配置或解析失败；
- 捕获宽泛错误后继续生成“看起来成功”的 DOCX；
- 未识别 OOXML 节点时静默删除；
- emitter 自动补关系、修表格、猜命名空间或切换 conformance；
- 多层 `if let` / `or_else` 尝试若干不等价解释；
- 返回空集合、空字符串或占位对象表示失败；
- “best effort” 分支没有显式策略与诊断。

调用方必须得到成功值、明确错误，或领域模型中的显式决策。

### 10.2 领域 fallback 不是代码兜底

Word capability 的 `FallbackPolicy` 是产品语义：目标 profile 不支持某功能时，由 MIR 选择一个已声明表示。它必须：

- 在 lowering 阶段显式决定；
- 记录损失原因；
- 受 `Deny` / `Warn` / `Allow` 策略约束；
- 进入 capability manifest；
- 不由 emitter 临时猜测。

这与捕获错误后静默降级完全不同。

### 10.3 禁止 SHA-256 等防御性校验

当前项目不得添加以下代码：

- 在 AST、HIR、MIR、LIR 阶段之间计算 SHA-256 以“验证未被篡改”；
- 对刚写出的 DOCX 再计算 checksum 作为成功条件；
- 为普通资产、配置或缓存生成完整性 manifest；
- 用哈希比较替代 typed ID、版本号或明确的缓存键；
- 为并不存在的攻击面增加多套摘要、签名或重复读取。

如果未来实现 OOXML 数字签名、外部协议明确要求的摘要或经过测量证明必要的内容寻址缓存，必须作为独立功能设计；不得以防御性 helper 顺手加入。

## 11. 所有权、分配与性能

### 11.1 借用优先

- 能借用就不克隆；优先 `&str`、`&[T]`、迭代器和 typed view。
- 跨阶段真正转移所有权时按值传递，不用 `Arc` 掩盖生命周期设计。
- `Cow`、`Arc`、`Rc` 只在确有共享或条件所有权时使用。
- 不为调用一个方法临时构造 `String`、`Vec` 或中间 map。
- `to_owned` / `clone` 必须能解释所有权边界；热路径中的 clone 需要审查。

### 11.2 容器选择

- 默认使用标准库容器。
- 需要稳定输出顺序时使用显式排序或有序容器，不依赖 `HashMap` 迭代顺序。
- arena 存储长期 IR 节点，边使用边分配 typed ID。
- 小集合仍先用 `Vec`；只有测量显示收益时引入 `SmallVec` 等专用容器。
- 不为避免一次清晰线性扫描维护多个易失同步的索引。

### 11.3 I/O 与并发

- XML 与 ZIP 使用流式 writer；不把完整包复制到多个 `Vec<u8>`。
- 接受 writer 时优先 `W: Write`，让调用者决定文件、内存或网络适配器；Rust API Guidelines 也推荐泛型 `Read` / `Write` 边界 [源 1]。
- 只有存在并发执行需求时才要求 `Send + Sync`。
- 核心编译流水线默认同步且确定；不为“现代化”引入 async。
- 并行化必须保持诊断顺序、ID 分配和 ZIP 输出确定。

## 12. 命名

### 12.1 基本规则

遵循 Rust 命名惯例 [源 1][源 6]：

- 类型、trait、enum variant：`UpperCamelCase`；
- 模块、方法、字段、局部变量：`snake_case`；
- 常量：`SCREAMING_SNAKE_CASE`；
- 构造器：`new`、`with_*`、`from_*`、`try_from_*`；
- getter 不加 `get_`；用 `text()`、`text_mut()`；
- 转换按成本与所有权使用 `as_*`、`to_*`、`into_*`。

### 12.2 短而精炼

命名必须短，但不能靠生僻缩写压缩信息。

推荐词汇：

| 含义 | 名称 |
|---|---|
| 文档 | `Doc` |
| 前端抽象树 | `SurfaceAst` / `CoreAst`；泛指两者时才用 `Ast` |
| 高/中/低层 IR | Rust 类型片段用 `Hir` / `Mir` / `Lir`，文档层名统一写 `HIR` / `MIR` / `LIR` |
| DOCX | `Docx` |
| XML 名称 | `XmlName` |
| 部件 | `Part` / `PartId` |
| 关系 | `Rel` / `RelId` |
| 源码范围 | `Span` |
| 诊断 | `Diag` 仅限内部；公开 API 用 `Diagnostic` |
| lowering | 类型 `Lower`，方法 `lower` |
| emission | 类型 `Emitter`，方法 `emit` |

禁止词汇：

- `Data`、`Info`、`Object`、`Thing` 等无区分度后缀；
- `Manager`、`Processor`、`Handler`，除非它确实描述一个外部协议角色；
- `Helper`、`Util`、`Common`、`Base`；
- `IThing` trait 前缀；
- `do_*`、`handle_*` 等不说明结果的动词；
- `final_*`、`new_*`、`v2_*` 等时间性命名。

局部变量可使用 `i`、`n`、`id`、`cx` 等短名，但作用域必须足够小。公开类型和方法不能只靠上下文猜含义。

### 12.3 名称与成本一致

- `as_*` 不应分配；
- `to_*` 可以计算或分配；
- `into_*` 消耗所有权；
- `validate` 只检查，不偷偷正规化；
- `normalize` 返回或产生正规形，不静默丢数据；
- `emit` 写出，不做 capability 决策；
- `load` 执行 I/O，`parse` 只解析已有输入。

## 13. API 设计

### 13.1 参数与返回值

- 用类型表达参数含义，避免多个相邻 `bool`。
- 不使用 out-parameter；返回拥有的结果或明确借用。
- 复杂操作返回结果对象，例如 `CompileOutcome`，而不是五元组。
- collection API 使用 `iter`、`iter_mut`、`into_iter` 惯例。
- 转换优先实现标准 `From`、`TryFrom`、`AsRef`；只在语义更具体时使用自定义方法。
- 不暴露底层第三方库类型作为稳定 public API，除非该依赖本身就是契约。

### 13.2 builder

仅当对象有多项可选配置或分阶段装配时使用 builder。builder 必须：

- 构造时接收必填值；
- 方法名称直接对应领域选项；
- 终结方法返回 `Result<T, E>` 或有效 `T`；
- 不用 `Option` 暂存本可由类型状态表达的必填阶段；
- 不生成一套与目标类型重复的 setter 噪声。

### 13.3 稳定性

- 初期 public API 保持小；先证明边界，再稳定扩展面。
- public enum 若允许未来增加 variant，应明确非穷尽策略；内部 enum 保持穷尽。
- 不通过隐藏 fallback 保持兼容；需要破坏性变更时一次迁移所有内部调用方。
- feature 名直接描述能力，不使用 `use-*`、`with-*` 等占位前缀 [源 6]。

## 14. 诊断、日志与可观察性

- 编译器诊断是结构化数据，不是提前格式化的字符串。
- 每条用户诊断包含阶段、代码、主 span、消息；相关时增加 label、note、help 和 suggestion。
- 核心库不直接写 stdout/stderr。
- 不为正常控制流打日志。
- 日志不得替代错误返回或诊断。
- 不加入“以防以后排查”的全量 IR dump、哈希或重复序列化；需要时通过显式调试命令按需生成。

## 15. 测试与文档

### 15.1 测试行为

- 测试可观察契约：解析结果、lowering 不变量、schema 拒绝、关系图、确定性输出、round-trip 保真边界。
- 不测试私有字段排列、函数调用次数或源码文本。
- 每个测试应能防住一个合理 bug。
- fixture 小而可读；大 DOCX fixture 必须说明覆盖的特性。
- snapshot 用于稳定且人工可审查的结构输出，不用于掩盖复杂断言。
- 测试入口可以是 `#[test]` 自由函数；其逻辑应调用类型方法，并保持短小。

### 15.2 rustdoc

- public 类型说明责任与不变量，不复述字段名。
- fallible 方法写明 `# Errors`；可能 panic 的 public 方法写明 `# Panics`。
- unsafe API 若未来获准，必须写 `# Safety`。
- 示例使用 `?` 传播错误，不用 `unwrap` [源 1]。
- 不在 rustdoc 承诺尚未稳定的实现细节。

## 16. lint 与审查门槛

基础门槛：

```text
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

规则：

- 不用 crate 级 `allow` 消音；局部允许必须有紧邻理由。
- 不盲目启用所有 pedantic lint；启用后必须全项目一致。
- `unsafe` 默认禁止。确有必要时先形成独立设计与安全不变量，再局部开放。
- 依赖必须承担明确职责；不因一个小 helper 引入大型 crate。
- 不运行自制 SHA-256、全仓扫描或重复解析作为“额外保险”。

## 17. 项目落地模式

### 17.1 编译 facade

外部调用者只面对少量 facade 类型：

```text
Compiler<S, A>
├── check(&self, request: CheckRequest) -> CheckOutcome
├── build(&self, request: BuildRequest, out: W) -> BuildOutcome
└── open(&self, input: R) -> OpenOutcome
```

其中 `S`、`A`、`R`、`W` 分别由小 trait 或标准 I/O trait 约束。内部 parser、resolver、lowerer、validator、emitter 不直接成为公共万能入口。

### 17.2 lowering 类型

每个跨层转换由专有 `struct` 拥有：

```text
SurfaceDesugar::lower -> core::Document
CoreLower::lower      -> hir::Document
HirLower::lower       -> mir::Document
MirLower::lower       -> lir::PackagePlan
Emitter::emit         -> DOCX bytes
```

每个类型只持有所需依赖。禁止一个 `Context` 同时暴露 source map、schema、assets、diagnostics、ZIP writer 和所有 arena。

### 17.3 schema 与 OOXML

- 支持面由少量语义类型与 schema catalog 组合表达。
- 不为每个 XSD element 生成一个 public Rust `struct`。
- `XmlName`、`SchemaTypeId`、`SchemaValue`、`PartSpec`、`RelSpec` 是稳定底层词汇。
- schema lookup 使用 trait 或 catalog 方法，不使用自由函数表。
- unknown/opaque 内容必须显式建模；不能由空 variant 或默认字符串兜底。

## 18. 代码评审清单

### 类型与边界

- [ ] 非法状态是否尽量不可构造？
- [ ] ID、单位和状态是否由专有类型表达？
- [ ] 新 trait 是否位于真实 seam，且接口足够小？
- [ ] 能用封闭 `enum` 时是否避免了不必要的 trait object？
- [ ] public 字段是否确有必要？

### 函数与归属

- [ ] 生产行为是否全部属于 `struct` / `enum` / `trait`？
- [ ] 是否出现 `utils`、`helper`、空 `Manager` 或自由函数？
- [ ] 方法是否由真正拥有不变量的类型承担？
- [ ] 过程宏、`main`、测试入口是否只做装配或转发？

### 泛型与性能

- [ ] 每个泛型参数是否对应真实变化方向？
- [ ] bounds 是否最小，是否误加 `Clone + Send + Sync + 'static`？
- [ ] 是否存在可避免的 clone、分配、中间 `Vec` 或完整文档复制？
- [ ] 是否以明确排序保证确定性？

### 宏

- [ ] 是否用宏批量生成了 `struct`？若是，拒绝。
- [ ] 过程宏是否只生成窄而可审查的实现或元数据？
- [ ] 过程宏是否纯、确定、保留 span 且有错误测试？

### 错误与兜底

- [ ] 是否静默默认、吞错、跳过 unknown 或自动修复？
- [ ] capability fallback 是否在 MIR 显式决定并可诊断？
- [ ] 是否重复校验已由类型保证的数据？
- [ ] 是否添加 SHA-256、checksum、manifest 或重复读取作为防御性保险？若是，删除。

### 命名

- [ ] 名称是否短、具体且符合 Rust casing？
- [ ] 是否出现 `Helper`、`Util`、`Common`、`Base`、`Manager` 等空泛词？
- [ ] `as_` / `to_` / `into_` 是否与成本和所有权一致？
- [ ] getter 是否避免无意义的 `get_`？

## 19. 一手来源

1. **Rust API Guidelines Checklist**：https://rust-lang.github.io/api-guidelines/checklist.html
2. **Rust API Guidelines — Type safety**：https://rust-lang.github.io/api-guidelines/type-safety.html
3. **The Rust Reference — Traits**：https://doc.rust-lang.org/reference/items/traits.html
4. **The Rust Reference — Generic parameters**：https://doc.rust-lang.org/reference/items/generics.html
5. **The Rust Reference — Procedural macros**：https://doc.rust-lang.org/reference/procedural-macros.html
6. **Rust API Guidelines — Naming**：https://rust-lang.github.io/api-guidelines/naming.html
