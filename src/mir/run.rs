use crate::math::{MathAlignment, MathExpr};
use crate::source::{SourceSpan, TextProvenance};

use super::{
    InlineDrawing, NoteReference, PropertyText, WordCharacterStyleId, WordCharacterStyleProperties,
    WordColor, WordFieldPlan, WordFontSize,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct RunProperties {
    direct: WordCharacterStyleProperties,
    character_style: Option<WordCharacterStyleId>,
}

impl RunProperties {
    pub(crate) fn with_bold(mut self) -> Self {
        self.direct = self.direct.with_bold();
        self
    }

    pub(crate) fn with_italic(mut self) -> Self {
        self.direct = self.direct.with_italic();
        self
    }

    pub(crate) fn with_underline(mut self) -> Self {
        self.direct = self.direct.with_underline();
        self
    }

    pub(crate) fn with_superscript(mut self) -> Self {
        self.direct = self.direct.with_superscript();
        self
    }

    pub(crate) fn with_subscript(mut self) -> Self {
        self.direct = self.direct.with_subscript();
        self
    }

    pub(crate) fn with_strikethrough(mut self) -> Self {
        self.direct = self.direct.with_strikethrough();
        self
    }

    pub(crate) fn with_span_format(
        mut self,
        style: Option<WordCharacterStyleId>,
        direct: WordCharacterStyleProperties,
    ) -> Self {
        if style.is_some() {
            self.character_style = style;
        }
        self.direct.overlay(direct);
        self
    }

    pub(crate) fn into_parts(self) -> (Option<WordCharacterStyleId>, WordCharacterStyleProperties) {
        (self.character_style, self.direct)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordBreakClear {
    None,
    Left,
    Right,
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordBreakKind {
    TextWrapping { clear: Option<WordBreakClear> },
    Page,
    Column,
}

pub(crate) struct WordSymbol {
    font: PropertyText,
    char_code: u16,
}

impl WordSymbol {
    pub(crate) const fn new(font: PropertyText, char_code: u16) -> Self {
        Self { font, char_code }
    }

    pub(crate) fn into_parts(self) -> (PropertyText, u16) {
        (self.font, self.char_code)
    }
}

pub(crate) struct MirMath {
    expression: MathExpr,
    display: bool,
    is_para: bool,
    alignment: MathAlignment,
    font_size: Option<WordFontSize>,
    color: Option<WordColor>,
}

impl MirMath {
    pub(crate) const fn new(
        expression: MathExpr,
        display: bool,
        is_para: bool,
        alignment: MathAlignment,
        font_size: Option<WordFontSize>,
        color: Option<WordColor>,
    ) -> Self {
        Self {
            expression,
            display,
            is_para,
            alignment,
            font_size,
            color,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        MathExpr,
        bool,
        bool,
        MathAlignment,
        Option<WordFontSize>,
        Option<WordColor>,
    ) {
        (
            self.expression,
            self.display,
            self.is_para,
            self.alignment,
            self.font_size,
            self.color,
        )
    }
}

pub(crate) enum RunContent {
    Text {
        text: String,
        provenance: TextProvenance,
    },
    Field(WordFieldPlan),
    NoteReference(NoteReference),
    Break(WordBreakKind),
    Tab,
    Symbol(WordSymbol),
    Drawing(InlineDrawing),
    Math(MirMath),
}

pub(crate) struct Run {
    content: RunContent,
    properties: RunProperties,
    origin: Option<SourceSpan>,
}

impl Run {
    pub(crate) const fn new(
        text: String,
        properties: RunProperties,
        provenance: TextProvenance,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Text { text, provenance },
            properties,
            origin,
        }
    }

    pub(crate) const fn field(
        field: WordFieldPlan,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Field(field),
            properties,
            origin,
        }
    }

    pub(crate) const fn note_reference(
        reference: NoteReference,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::NoteReference(reference),
            properties,
            origin,
        }
    }

    pub(crate) const fn break_run(
        kind: WordBreakKind,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Break(kind),
            properties,
            origin,
        }
    }

    pub(crate) const fn tab(properties: RunProperties, origin: Option<SourceSpan>) -> Self {
        Self {
            content: RunContent::Tab,
            properties,
            origin,
        }
    }

    pub(crate) const fn symbol(
        symbol: WordSymbol,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Symbol(symbol),
            properties,
            origin,
        }
    }

    pub(crate) const fn drawing(
        drawing: InlineDrawing,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Drawing(drawing),
            properties,
            origin,
        }
    }

    pub(crate) const fn math(
        math: MirMath,
        properties: RunProperties,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            content: RunContent::Math(math),
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (RunContent, RunProperties, Option<SourceSpan>) {
        (self.content, self.properties, self.origin)
    }

    pub(crate) const fn properties(&self) -> &RunProperties {
        &self.properties
    }

    pub(crate) const fn is_text(&self) -> bool {
        matches!(self.content, RunContent::Text { .. })
    }

    pub(crate) fn append(&mut self, run: Self) {
        let (
            RunContent::Text { text, provenance },
            RunContent::Text {
                text: next_text,
                provenance: next_provenance,
            },
        ) = (&mut self.content, run.content)
        else {
            unreachable!("only adjacent text runs may be coalesced");
        };
        let output_start = text.len();
        text.push_str(&next_text);
        provenance.append_shifted(output_start, next_provenance);
        self.origin = match (self.origin, run.origin) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        };
    }
}
