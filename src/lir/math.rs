use super::{RgbColor, Text, Twips, WordFontSize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordMathAlignment {
    Center,
    CenterGroup,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordMathBreakBinary {
    Before,
    After,
    Repeat,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordMathBreakBinarySub {
    MinusMinus,
    MinusPlus,
    PlusMinus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordMathLimitLocation {
    SubSup,
    UnderOver,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordMathSettings {
    pub(crate) font: Text,
    pub(crate) break_binary: Option<WordMathBreakBinary>,
    pub(crate) break_binary_sub: Option<WordMathBreakBinarySub>,
    pub(crate) small_frac: Option<bool>,
    pub(crate) display_defaults: Option<bool>,
    pub(crate) left_margin: Option<Twips>,
    pub(crate) right_margin: Option<Twips>,
    pub(crate) default_alignment: Option<WordMathAlignment>,
    pub(crate) wrap_indent: Option<Twips>,
    pub(crate) integral_limits: Option<WordMathLimitLocation>,
    pub(crate) nary_limits: Option<WordMathLimitLocation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OmmlScript {
    Script,
    Fraktur,
    DoubleStruck,
    SansSerif,
    Monospace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OmmlStyle {
    Plain,
    Bold,
    Italic,
    BoldItalic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OmmlFractionType {
    Bar,
    NoBar,
    Skewed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OmmlBarPosition {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OmmlMatrixAlign {
    Left,
    Center,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OmmlRun {
    pub(crate) text: Text,
    pub(crate) normal: bool,
    pub(crate) script: Option<OmmlScript>,
    pub(crate) style: Option<OmmlStyle>,
    pub(crate) align: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum OmmlNode {
    Run(OmmlRun),
    Fraction {
        kind: OmmlFractionType,
        numerator: Vec<OmmlNode>,
        denominator: Vec<OmmlNode>,
    },
    Radical {
        degree: Option<Vec<OmmlNode>>,
        radicand: Vec<OmmlNode>,
    },
    Subscript {
        base: Vec<OmmlNode>,
        subscript: Vec<OmmlNode>,
    },
    Superscript {
        base: Vec<OmmlNode>,
        superscript: Vec<OmmlNode>,
    },
    SubSuperscript {
        base: Vec<OmmlNode>,
        subscript: Vec<OmmlNode>,
        superscript: Vec<OmmlNode>,
    },
    Nary {
        chr: Text,
        lim_loc: WordMathLimitLocation,
        grow: bool,
        subscript: Option<Vec<OmmlNode>>,
        superscript: Option<Vec<OmmlNode>>,
        body: Vec<OmmlNode>,
    },
    Delimiter {
        open: Option<Text>,
        close: Option<Text>,
        body: Vec<OmmlNode>,
    },
    Function {
        name: Vec<OmmlNode>,
        argument: Vec<OmmlNode>,
    },
    LimitLow {
        base: Vec<OmmlNode>,
        limit: Vec<OmmlNode>,
    },
    LimitUpp {
        base: Vec<OmmlNode>,
        limit: Vec<OmmlNode>,
    },
    Accent {
        chr: Text,
        body: Vec<OmmlNode>,
    },
    Bar {
        position: OmmlBarPosition,
        body: Vec<OmmlNode>,
    },
    GroupChar {
        chr: Text,
        position: OmmlBarPosition,
        vert_jc: OmmlBarPosition,
        body: Vec<OmmlNode>,
    },
    Matrix {
        rows: Vec<Vec<Vec<OmmlNode>>>,
        col_align: OmmlMatrixAlign,
    },
    EquationArray {
        rows: Vec<Vec<OmmlNode>>,
    },
    BorderBox {
        body: Vec<OmmlNode>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordMath {
    nodes: Vec<OmmlNode>,
    is_para: bool,
    alignment: WordMathAlignment,
    font_size: Option<WordFontSize>,
    color: Option<RgbColor>,
}

impl WordMath {
    pub(crate) const fn new(
        nodes: Vec<OmmlNode>,
        is_para: bool,
        alignment: WordMathAlignment,
        font_size: Option<WordFontSize>,
        color: Option<RgbColor>,
    ) -> Self {
        Self {
            nodes,
            is_para,
            alignment,
            font_size,
            color,
        }
    }

    pub(crate) fn nodes(&self) -> &[OmmlNode] {
        &self.nodes
    }

    pub(crate) const fn is_para(&self) -> bool {
        self.is_para
    }

    pub(crate) const fn alignment(&self) -> WordMathAlignment {
        self.alignment
    }

    pub(crate) const fn font_size(&self) -> Option<WordFontSize> {
        self.font_size
    }

    pub(crate) const fn color(&self) -> Option<RgbColor> {
        self.color
    }
}
