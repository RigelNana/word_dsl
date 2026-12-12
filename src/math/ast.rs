/// Semantic mathematical expression tree shared across Core, HIR, and MIR.
///
/// Format-independent by design: LaTeX is an input adapter into `MathExpr`, and
/// OMML (`m:oMath` / `m:oMathPara`) is an output lowering in `lower` -> `lir`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MathExpr {
    nodes: Vec<MathNode>,
}

impl MathExpr {
    pub(crate) const fn new(nodes: Vec<MathNode>) -> Self {
        Self { nodes }
    }

    pub(crate) const fn empty() -> Self {
        Self { nodes: Vec::new() }
    }

    pub(crate) fn single(node: MathNode) -> Self {
        Self { nodes: vec![node] }
    }

    pub(crate) fn into_nodes(self) -> Vec<MathNode> {
        self.nodes
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// Visual/semantic style applied to an atomic math run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathStyle {
    /// OMML default: single Latin/Greek variables are math-italic, numbers/operators upright.
    Default,
    /// Upright roman math (`\mathrm`, `\operatorname`, named functions).
    Roman,
    /// Normal prose text (`\text`, emits `<m:nor/><m:sty m:val="p"/>` and preserves whitespace).
    Text,
    /// Explicit math italic (`\mathit`).
    Italic,
    /// Upright bold (`\mathbf`).
    Bold,
    /// Bold italic (`\boldsymbol`, `\bm`).
    BoldItalic,
    /// Blackboard bold (`\mathbb`).
    DoubleStruck,
    /// Calligraphic / script (`\mathcal`, `\mathscr`).
    Script,
    /// Fraktur (`\mathfrak`).
    Fraktur,
    /// Sans-serif (`\mathsf`).
    SansSerif,
    /// Monospace (`\mathtt`).
    Monospace,
}

/// Semantic class of a leaf atom inside a `MathExpr`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathAtomKind {
    Identifier,
    Number,
    Operator,
    Punctuation,
    Delimiter,
    Text,
    Space,
}

/// Presentation kind of a fraction node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FractionKind {
    /// Standard horizontal bar (`\frac`, `\dfrac`, `\tfrac`).
    Bar,
    /// Stacked without a bar (`\binom`).
    NoBar,
    /// Skewed slash fraction (`\sfrac`).
    Skewed,
}

/// Big n-ary operator kind (`<m:nary>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NaryKind {
    Sum,
    Product,
    Coproduct,
    Integral,
    DoubleIntegral,
    TripleIntegral,
    ContourIntegral,
    BigUnion,
    BigIntersection,
    BigOr,
    BigAnd,
    BigOplus,
    BigOtimes,
}

impl NaryKind {
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Self::Sum => "\u{2211}",             // ∑
            Self::Product => "\u{220F}",         // ∏
            Self::Coproduct => "\u{2210}",       // ∐
            Self::Integral => "\u{222B}",        // ∫
            Self::DoubleIntegral => "\u{222C}",  // ∬
            Self::TripleIntegral => "\u{222D}",  // ∭
            Self::ContourIntegral => "\u{222E}", // ∮
            Self::BigUnion => "\u{22C3}",        // ⋃
            Self::BigIntersection => "\u{22C2}", // ⋂
            Self::BigOr => "\u{22C1}",           // ⋁
            Self::BigAnd => "\u{22C0}",          // ⋀
            Self::BigOplus => "\u{2A01}",        // ⨁
            Self::BigOtimes => "\u{2A02}",       // ⨂
        }
    }

    pub(crate) const fn is_integral(self) -> bool {
        matches!(
            self,
            Self::Integral | Self::DoubleIntegral | Self::TripleIntegral | Self::ContourIntegral
        )
    }
}

/// Limit placement override on an n-ary operator (`\limits` / `\nolimits`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NaryLimitPlacement {
    Default,
    UnderOver,
    SubSup,
}

/// Combining accent kind (`<m:acc>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathAccentKind {
    Hat,
    Tilde,
    Bar,
    Vec,
    Dot,
    DoubleDot,
    Check,
    Acute,
    Grave,
    Breve,
}

impl MathAccentKind {
    pub(crate) const fn combining_char(self) -> &'static str {
        match self {
            Self::Hat => "\u{0302}",       // ̂
            Self::Tilde => "\u{0303}",     // ̃
            Self::Bar => "\u{0304}",       // ̄
            Self::Vec => "\u{20D7}",       // ⃗
            Self::Dot => "\u{0307}",       // ̇
            Self::DoubleDot => "\u{0308}", // ̈
            Self::Check => "\u{030C}",     // ̌
            Self::Acute => "\u{0301}",     // ́
            Self::Grave => "\u{0300}",     // ̀
            Self::Breve => "\u{0306}",     // ̆
        }
    }
}

/// Position of a full-width overline/underline bar (`<m:bar>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathBarPosition {
    Top,
    Bottom,
}

/// Grouping brace kind (`<m:groupChr>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathGroupCharKind {
    Overbrace,
    Underbrace,
}

impl MathGroupCharKind {
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Self::Overbrace => "\u{23DE}",  // ⏞
            Self::Underbrace => "\u{23DF}", // ⏟
        }
    }
}

/// Display math paragraph alignment (`<m:oMathParaPr><m:jc>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathAlignment {
    Center,
    CenterGroup,
    Left,
    Right,
}

/// Binary operator line-break behavior (`<m:mathPr><m:brkBin>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathBreakBinary {
    Before,
    After,
    Repeat,
}

/// Subtraction operator line-break behavior (`<m:mathPr><m:brkBinSub>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathBreakBinarySub {
    MinusMinus,
    MinusPlus,
    PlusMinus,
}

/// Limit placement defaults for integrals / n-ary operators (`<m:mathPr>`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MathLimitLocation {
    SubSup,
    UnderOver,
}

/// One semantic node in a [`MathExpr`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum MathNode {
    Atom {
        text: String,
        kind: MathAtomKind,
        style: MathStyle,
    },
    Group(MathExpr),
    Fraction {
        numerator: MathExpr,
        denominator: MathExpr,
        kind: FractionKind,
    },
    Radical {
        radicand: MathExpr,
        degree: Option<MathExpr>,
    },
    Script {
        base: MathExpr,
        subscript: Option<MathExpr>,
        superscript: Option<MathExpr>,
    },
    Nary {
        kind: NaryKind,
        subscript: Option<MathExpr>,
        superscript: Option<MathExpr>,
        body: MathExpr,
        limits: NaryLimitPlacement,
    },
    Delimiter {
        open: Option<String>,
        close: Option<String>,
        body: MathExpr,
    },
    Function {
        name: MathExpr,
        argument: MathExpr,
    },
    Limit {
        base: MathExpr,
        limit: MathExpr,
        is_upper: bool,
    },
    Accent {
        kind: MathAccentKind,
        body: MathExpr,
    },
    Bar {
        position: MathBarPosition,
        body: MathExpr,
    },
    GroupChar {
        kind: MathGroupCharKind,
        body: MathExpr,
        annotation: Option<MathExpr>,
    },
    Matrix {
        rows: Vec<Vec<MathExpr>>,
        open: Option<String>,
        close: Option<String>,
    },
    Cases {
        rows: Vec<Vec<MathExpr>>,
    },
    Aligned {
        rows: Vec<MathExpr>,
    },
    AlignMarker,
    Boxed(MathExpr),
}
