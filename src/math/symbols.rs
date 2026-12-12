use super::ast::{
    MathAccentKind, MathAtomKind, MathBarPosition, MathGroupCharKind, MathStyle, NaryKind,
};

/// Classification of a LaTeX control sequence in math mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LatexCommand {
    /// Emits a leaf Unicode symbol/operator/letter atom.
    Symbol {
        text: &'static str,
        kind: MathAtomKind,
        style: MathStyle,
    },
    /// Big n-ary operator (`\sum`, `\prod`, `\int`, ...).
    Nary(NaryKind),
    /// Named mathematical function (`\sin`, `\cos`, `\max`, `\lim`, ...).
    NamedFunction {
        name: &'static str,
        takes_limits: bool,
    },
    /// Style wrapper (`\mathrm{...}`, `\mathbf{...}`, `\mathbb{...}`, ...).
    Style(MathStyle),
    /// Combining accent (`\hat{...}`, `\vec{...}`, ...).
    Accent(MathAccentKind),
    /// Overline / underline bar (`\overline{...}`, `\underline{...}`).
    Bar(MathBarPosition),
    /// Overbrace / underbrace (`\overbrace{...}`, `\underbrace{...}`).
    GroupChar(MathGroupCharKind),
    /// `\frac`, `\dfrac`, `\tfrac`.
    Frac,
    /// `\sfrac`.
    SkewedFrac,
    /// `\binom`, `\dbinom`, `\tbinom`.
    Binom,
    /// `\sqrt[n]{x}` or `\sqrt{x}`.
    Sqrt,
    /// `\text{...}` / `\mbox{...}` (verbatim text mode preserving spaces).
    Text,
    /// `\operatorname{...}` (upright operator name).
    OperatorName,
    /// `\overset{top}{base}`.
    Overset,
    /// `\underset{bot}{base}`.
    Undersets,
    /// `\boxed{...}`.
    Boxed,
    /// `\left` stretchy delimiter open.
    Left,
    /// `\right` stretchy delimiter close.
    Right,
    /// Explicit size modifier (`\big`, `\Big`, `\bigg`, `\Bigg`, `\bigl`, etc.) — parses next delimiter.
    BigDelimiter,
    /// `\limits` modifier on preceding/following n-ary or limit operator.
    Limits,
    /// `\nolimits` modifier.
    NoLimits,
    /// `\begin{env}`.
    Begin,
    /// `\end{env}`.
    End,
    /// Display/text/script style hints (`\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle`) — accepted as no-op layout hints.
    StyleHint,
}

impl LatexCommand {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        // Check structural/special commands first.
        match name {
            "frac" | "dfrac" | "tfrac" => return Some(Self::Frac),
            "sfrac" => return Some(Self::SkewedFrac),
            "binom" | "dbinom" | "tbinom" => return Some(Self::Binom),
            "sqrt" => return Some(Self::Sqrt),
            "text" | "textrm" | "mbox" => return Some(Self::Text),
            "operatorname" => return Some(Self::OperatorName),
            "overset" | "stackrel" => return Some(Self::Overset),
            "underset" => return Some(Self::Undersets),
            "boxed" => return Some(Self::Boxed),
            "left" => return Some(Self::Left),
            "right" => return Some(Self::Right),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "Biggl" | "Biggr" | "bigm" | "Bigm" => return Some(Self::BigDelimiter),
            "limits" => return Some(Self::Limits),
            "nolimits" => return Some(Self::NoLimits),
            "begin" => return Some(Self::Begin),
            "end" => return Some(Self::End),
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => {
                return Some(Self::StyleHint);
            }
            _ => {}
        }

        // Style commands
        match name {
            "mathrm" | "rm" => return Some(Self::Style(MathStyle::Roman)),
            "mathit" | "it" => return Some(Self::Style(MathStyle::Italic)),
            "mathbf" | "bf" | "textbf" => return Some(Self::Style(MathStyle::Bold)),
            "boldsymbol" | "bm" => return Some(Self::Style(MathStyle::BoldItalic)),
            "mathbb" => return Some(Self::Style(MathStyle::DoubleStruck)),
            "mathcal" | "mathscr" => return Some(Self::Style(MathStyle::Script)),
            "mathfrak" => return Some(Self::Style(MathStyle::Fraktur)),
            "mathsf" => return Some(Self::Style(MathStyle::SansSerif)),
            "mathtt" | "texttt" => return Some(Self::Style(MathStyle::Monospace)),
            _ => {}
        }

        // Accents, bars, group chars
        match name {
            "hat" | "widehat" => return Some(Self::Accent(MathAccentKind::Hat)),
            "tilde" | "widetilde" => return Some(Self::Accent(MathAccentKind::Tilde)),
            "bar" => return Some(Self::Accent(MathAccentKind::Bar)),
            "vec" | "overrightarrow" => return Some(Self::Accent(MathAccentKind::Vec)),
            "dot" => return Some(Self::Accent(MathAccentKind::Dot)),
            "ddot" => return Some(Self::Accent(MathAccentKind::DoubleDot)),
            "check" => return Some(Self::Accent(MathAccentKind::Check)),
            "acute" => return Some(Self::Accent(MathAccentKind::Acute)),
            "grave" => return Some(Self::Accent(MathAccentKind::Grave)),
            "breve" => return Some(Self::Accent(MathAccentKind::Breve)),
            "overline" => return Some(Self::Bar(MathBarPosition::Top)),
            "underline" => return Some(Self::Bar(MathBarPosition::Bottom)),
            "overbrace" => return Some(Self::GroupChar(MathGroupCharKind::Overbrace)),
            "underbrace" => return Some(Self::GroupChar(MathGroupCharKind::Underbrace)),
            _ => {}
        }

        // N-ary operators
        match name {
            "sum" => return Some(Self::Nary(NaryKind::Sum)),
            "prod" => return Some(Self::Nary(NaryKind::Product)),
            "coprod" => return Some(Self::Nary(NaryKind::Coproduct)),
            "int" => return Some(Self::Nary(NaryKind::Integral)),
            "iint" => return Some(Self::Nary(NaryKind::DoubleIntegral)),
            "iiint" => return Some(Self::Nary(NaryKind::TripleIntegral)),
            "oint" => return Some(Self::Nary(NaryKind::ContourIntegral)),
            "bigcup" => return Some(Self::Nary(NaryKind::BigUnion)),
            "bigcap" => return Some(Self::Nary(NaryKind::BigIntersection)),
            "bigvee" => return Some(Self::Nary(NaryKind::BigOr)),
            "bigwedge" => return Some(Self::Nary(NaryKind::BigAnd)),
            "bigoplus" => return Some(Self::Nary(NaryKind::BigOplus)),
            "bigotimes" => return Some(Self::Nary(NaryKind::BigOtimes)),
            _ => {}
        }

        // Named standard functions
        if let Some(func) = Self::lookup_named_function(name) {
            return Some(func);
        }

        // Symbols: Greek, operators, relations, arrows, misc, spacing
        Self::lookup_symbol(name)
    }

    fn lookup_named_function(name: &str) -> Option<Self> {
        let (display, takes_limits) = match name {
            "lim" => ("lim", true),
            "limsup" => ("lim sup", true),
            "liminf" => ("lim inf", true),
            "max" => ("max", true),
            "min" => ("min", true),
            "sup" => ("sup", true),
            "inf" => ("inf", true),
            "argmax" => ("arg max", true),
            "argmin" => ("arg min", true),
            "det" => ("det", true),
            "Pr" => ("Pr", true),
            "gcd" => ("gcd", true),
            "sin" => ("sin", false),
            "cos" => ("cos", false),
            "tan" => ("tan", false),
            "cot" => ("cot", false),
            "sec" => ("sec", false),
            "csc" => ("csc", false),
            "arcsin" => ("arcsin", false),
            "arccos" => ("arccos", false),
            "arctan" => ("arctan", false),
            "sinh" => ("sinh", false),
            "cosh" => ("cosh", false),
            "tanh" => ("tanh", false),
            "coth" => ("coth", false),
            "exp" => ("exp", false),
            "log" => ("log", false),
            "ln" => ("ln", false),
            "lg" => ("lg", false),
            "arg" => ("arg", false),
            "deg" => ("deg", false),
            "dim" => ("dim", false),
            "hom" => ("hom", false),
            "ker" => ("ker", false),
            "mod" | "bmod" => ("mod", false),
            "Var" => ("Var", false),
            "Cov" => ("Cov", false),
            "diag" => ("diag", false),
            "sign" => ("sign", false),
            "tr" => ("tr", false),
            "rank" => ("rank", false),
            _ => return None,
        };
        Some(Self::NamedFunction {
            name: display,
            takes_limits,
        })
    }

    fn lookup_symbol(name: &str) -> Option<Self> {
        // Lowercase Greek (math italic by default in OMML)
        let lowercase_greek = match name {
            "alpha" => Some("\u{03B1}"),
            "beta" => Some("\u{03B2}"),
            "gamma" => Some("\u{03B3}"),
            "delta" => Some("\u{03B4}"),
            "epsilon" => Some("\u{03F5}"),
            "varepsilon" => Some("\u{03B5}"),
            "zeta" => Some("\u{03B6}"),
            "eta" => Some("\u{03B7}"),
            "theta" => Some("\u{03B8}"),
            "vartheta" => Some("\u{03D1}"),
            "iota" => Some("\u{03B9}"),
            "kappa" => Some("\u{03BA}"),
            "lambda" => Some("\u{03BB}"),
            "mu" => Some("\u{03BC}"),
            "nu" => Some("\u{03BD}"),
            "xi" => Some("\u{03BE}"),
            "omicron" => Some("\u{03BF}"),
            "pi" => Some("\u{03C0}"),
            "varpi" => Some("\u{03D6}"),
            "rho" => Some("\u{03C1}"),
            "varrho" => Some("\u{03F1}"),
            "sigma" => Some("\u{03C3}"),
            "varsigma" => Some("\u{03C2}"),
            "tau" => Some("\u{03C4}"),
            "upsilon" => Some("\u{03C5}"),
            "phi" => Some("\u{03D5}"),
            "varphi" => Some("\u{03C6}"),
            "chi" => Some("\u{03C7}"),
            "psi" => Some("\u{03C8}"),
            "omega" => Some("\u{03C9}"),
            _ => None,
        };
        if let Some(text) = lowercase_greek {
            return Some(Self::Symbol {
                text,
                kind: MathAtomKind::Identifier,
                style: MathStyle::Default,
            });
        }

        // Uppercase Greek (upright by LaTeX/ISO convention)
        let uppercase_greek = match name {
            "Gamma" => Some("\u{0393}"),
            "Delta" => Some("\u{0394}"),
            "Theta" => Some("\u{0398}"),
            "Lambda" => Some("\u{039B}"),
            "Xi" => Some("\u{039E}"),
            "Pi" => Some("\u{03A0}"),
            "Sigma" => Some("\u{03A3}"),
            "Upsilon" => Some("\u{03A5}"),
            "Phi" => Some("\u{03A6}"),
            "Psi" => Some("\u{03A8}"),
            "Omega" => Some("\u{03A9}"),
            _ => None,
        };
        if let Some(text) = uppercase_greek {
            return Some(Self::Symbol {
                text,
                kind: MathAtomKind::Identifier,
                style: MathStyle::Roman,
            });
        }

        // Spacing commands
        let space = match name {
            "," => Some("\u{2009}"),       // thin space
            ":" | ">" => Some("\u{205F}"), // medium math space
            ";" => Some("\u{2005}"),       // four-per-em space
            " " => Some(" "),
            "quad" => Some("\u{2001}"),          // em quad
            "qquad" => Some("\u{2001}\u{2001}"), // double em quad
            "!" => Some(""),                     // negative thin space (collapsed)
            _ => None,
        };
        if let Some(text) = space {
            return Some(Self::Symbol {
                text,
                kind: MathAtomKind::Space,
                style: MathStyle::Roman,
            });
        }

        // Escaped literal delimiters and punctuation
        let delim = match name {
            "{" => Some("{"),
            "}" => Some("}"),
            "|" | "Vert" | "lVert" | "rVert" => Some("\u{2016}"), // ‖
            "vert" | "lvert" | "rvert" => Some("|"),
            "langle" => Some("\u{27E8}"), // ⟨
            "rangle" => Some("\u{27E9}"), // ⟩
            "lfloor" => Some("\u{230A}"), // ⌊
            "rfloor" => Some("\u{230B}"), // ⌋
            "lceil" => Some("\u{2308}"),  // ⌈
            "rceil" => Some("\u{2309}"),  // ⌉
            "[" => Some("["),
            "]" => Some("]"),
            _ => None,
        };
        if let Some(text) = delim {
            return Some(Self::Symbol {
                text,
                kind: MathAtomKind::Delimiter,
                style: MathStyle::Roman,
            });
        }

        // Binary, relational, arrow, set, logic, and misc operators
        let op = match name {
            // Binary operators
            "pm" => Some("\u{00B1}"),             // ±
            "mp" => Some("\u{2213}"),             // ∓
            "times" => Some("\u{00D7}"),          // ×
            "div" => Some("\u{00F7}"),            // ÷
            "cdot" => Some("\u{22C5}"),           // ⋅
            "ast" => Some("\u{2217}"),            // ∗
            "star" => Some("\u{22C6}"),           // ⋆
            "circ" => Some("\u{2218}"),           // ∘
            "bullet" => Some("\u{2219}"),         // ∙
            "odot" => Some("\u{2299}"),           // ⊙
            "oplus" => Some("\u{2295}"),          // ⊕
            "ominus" => Some("\u{2296}"),         // ⊖
            "otimes" => Some("\u{2297}"),         // ⊗
            "oslash" => Some("\u{2298}"),         // ⊘
            "cap" => Some("\u{2229}"),            // ∩
            "cup" => Some("\u{222A}"),            // ∪
            "sqcap" => Some("\u{2293}"),          // ⊓
            "sqcup" => Some("\u{2294}"),          // ⊔
            "vee" | "lor" => Some("\u{2228}"),    // ∨
            "wedge" | "land" => Some("\u{2227}"), // ∧
            "setminus" => Some("\u{2216}"),       // ∖
            "wr" => Some("\u{2240}"),             // ≀
            "dagger" => Some("\u{2020}"),         // †
            "ddagger" => Some("\u{2021}"),        // ‡
            // Relations
            "leq" | "le" => Some("\u{2264}"), // ≤
            "geq" | "ge" => Some("\u{2265}"), // ≥
            "neq" | "ne" => Some("\u{2260}"), // ≠
            "approx" => Some("\u{2248}"),     // ≈
            "equiv" => Some("\u{2261}"),      // ≡
            "sim" => Some("\u{223C}"),        // ∼
            "simeq" => Some("\u{2243}"),      // ≃
            "cong" => Some("\u{2245}"),       // ≅
            "propto" => Some("\u{221D}"),     // ∝
            "ll" => Some("\u{226A}"),         // ≪
            "gg" => Some("\u{226B}"),         // ≫
            "prec" => Some("\u{227A}"),       // ≺
            "succ" => Some("\u{227B}"),       // ≻
            "preceq" => Some("\u{2AAF}"),     // ⪯
            "succeq" => Some("\u{2AB0}"),     // ⪰
            "subset" => Some("\u{2282}"),     // ⊂
            "supset" => Some("\u{2283}"),     // ⊃
            "subseteq" => Some("\u{2286}"),   // ⊆
            "supseteq" => Some("\u{2287}"),   // ⊇
            "nsubseteq" => Some("\u{2288}"),  // ⊈
            "in" => Some("\u{2208}"),         // ∈
            "notin" => Some("\u{2209}"),      // ∉
            "ni" => Some("\u{220B}"),         // ∋
            "mid" => Some("\u{2223}"),        // ∣
            "parallel" => Some("\u{2225}"),   // ∥
            "perp" => Some("\u{22A5}"),       // ⊥
            "models" => Some("\u{22A8}"),     // ⊨
            "vdash" => Some("\u{22A2}"),      // ⊢
            "dashv" => Some("\u{22A3}"),      // ⊣
            "coloneqq" => Some("\u{2254}"),   // ≔
            "triangleq" => Some("\u{225C}"),  // ≜
            // Arrows
            "to" | "rightarrow" => Some("\u{2192}"),  // →
            "leftarrow" | "gets" => Some("\u{2190}"), // ←
            "leftrightarrow" => Some("\u{2194}"),     // ↔
            "Rightarrow" | "implies" => Some("\u{21D2}"), // ⇒
            "Leftarrow" => Some("\u{21D0}"),          // ⇐
            "Leftrightarrow" | "iff" => Some("\u{21D4}"), // ⇔
            "longrightarrow" => Some("\u{27F6}"),     // ⟶
            "longleftarrow" => Some("\u{27F5}"),      // ⟵
            "longleftrightarrow" => Some("\u{27F7}"), // ⟷
            "Longrightarrow" => Some("\u{27F9}"),     // ⟹
            "Longleftarrow" => Some("\u{27F8}"),      // ⟸
            "Longleftrightarrow" => Some("\u{27FA}"), // ⟺
            "mapsto" => Some("\u{21A6}"),             // ↦
            "uparrow" => Some("\u{2191}"),            // ↑
            "downarrow" => Some("\u{2193}"),          // ↓
            "updownarrow" => Some("\u{2195}"),        // ↕
            "Uparrow" => Some("\u{21D1}"),            // ⇑
            "Downarrow" => Some("\u{21D3}"),          // ⇓
            "nearrow" => Some("\u{2197}"),            // ↗
            "searrow" => Some("\u{2198}"),            // ↘
            "hookrightarrow" => Some("\u{21AA}"),     // ↪
            // Logic, calculus, geometry, ellipses, misc
            "forall" => Some("\u{2200}"),         // ∀
            "exists" => Some("\u{2203}"),         // ∃
            "nexists" => Some("\u{2204}"),        // ∄
            "neg" | "lnot" => Some("\u{00AC}"),   // ¬
            "emptyset" => Some("\u{2205}"),       // ∅
            "varnothing" => Some("\u{2205}"),     // ∅
            "infty" => Some("\u{221E}"),          // ∞
            "partial" => Some("\u{2202}"),        // ∂
            "nabla" => Some("\u{2207}"),          // ∇
            "therefore" => Some("\u{2234}"),      // ∴
            "because" => Some("\u{2235}"),        // ∵
            "dots" | "ldots" => Some("\u{2026}"), // …
            "cdots" => Some("\u{22EF}"),          // ⋯
            "vdots" => Some("\u{22EE}"),          // ⋮
            "ddots" => Some("\u{22F1}"),          // ⋱
            "prime" => Some("\u{2032}"),          // ′
            "degree" => Some("\u{00B0}"),         // °
            "angle" => Some("\u{2220}"),          // ∠
            "triangle" => Some("\u{25B3}"),       // △
            "square" => Some("\u{25A1}"),         // □
            "top" => Some("\u{22A4}"),            // ⊤
            "bot" => Some("\u{22A5}"),            // ⊥
            "ell" => Some("\u{2113}"),            // ℓ
            "hbar" => Some("\u{210F}"),           // ℏ
            "Re" => Some("\u{211C}"),             // ℜ
            "Im" => Some("\u{2111}"),             // ℑ
            "aleph" => Some("\u{2135}"),          // ℵ
            "wp" => Some("\u{2118}"),             // ℘
            "%" => Some("%"),
            "$" => Some("$"),
            "#" => Some("#"),
            "&" => Some("&"),
            "_" => Some("_"),
            "backslash" => Some("\\"),
            _ => None,
        };
        op.map(|text| Self::Symbol {
            text,
            kind: MathAtomKind::Operator,
            style: MathStyle::Roman,
        })
    }

    pub(crate) fn delimiter_text(token: &str) -> Option<Option<&'static str>> {
        match token {
            "." => Some(None),
            "(" => Some(Some("(")),
            ")" => Some(Some(")")),
            "[" => Some(Some("[")),
            "]" => Some(Some("]")),
            "|" | "vert" | "lvert" | "rvert" => Some(Some("|")),
            "\\|" | "Vert" | "lVert" | "rVert" => Some(Some("\u{2016}")),
            "{" | "\\{" => Some(Some("{")),
            "}" | "\\}" => Some(Some("}")),
            "/" => Some(Some("/")),
            "backslash" => Some(Some("\\")),
            "langle" => Some(Some("\u{27E8}")),
            "rangle" => Some(Some("\u{27E9}")),
            "lfloor" => Some(Some("\u{230A}")),
            "rfloor" => Some(Some("\u{230B}")),
            "lceil" => Some(Some("\u{2308}")),
            "rceil" => Some(Some("\u{2309}")),
            _ => None,
        }
    }
}
