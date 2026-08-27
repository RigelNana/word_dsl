use crate::source::{SourceSpan, TextProvenance};

use super::{NoteReference, WordBaselinePosition, WordCharacterStyleId, WordFieldPlan};
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RunProperties {
    bold: bool,
    italic: bool,
    underline: bool,
    baseline: Option<WordBaselinePosition>,
    strikethrough: bool,
    character_style: Option<WordCharacterStyleId>,
}

impl RunProperties {
    pub(crate) const fn with_bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub(crate) const fn with_italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub(crate) const fn with_underline(mut self) -> Self {
        self.underline = true;
        self
    }

    pub(crate) const fn with_superscript(mut self) -> Self {
        self.baseline = Some(WordBaselinePosition::Superscript);
        self
    }

    pub(crate) const fn with_subscript(mut self) -> Self {
        self.baseline = Some(WordBaselinePosition::Subscript);
        self
    }

    pub(crate) const fn with_strikethrough(mut self) -> Self {
        self.strikethrough = true;
        self
    }

    pub(crate) const fn with_character_style(mut self, style: WordCharacterStyleId) -> Self {
        self.character_style = Some(style);
        self
    }

    pub(crate) const fn is_bold(self) -> bool {
        self.bold
    }

    pub(crate) const fn is_italic(self) -> bool {
        self.italic
    }

    pub(crate) const fn is_underlined(self) -> bool {
        self.underline
    }

    pub(crate) const fn baseline(self) -> Option<WordBaselinePosition> {
        self.baseline
    }

    pub(crate) const fn is_strikethrough(self) -> bool {
        self.strikethrough
    }

    pub(crate) const fn character_style(self) -> Option<WordCharacterStyleId> {
        self.character_style
    }
}

pub(crate) enum RunContent {
    Text {
        text: String,
        provenance: TextProvenance,
    },
    Field(WordFieldPlan),
    NoteReference(NoteReference),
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

    pub(crate) fn into_parts(self) -> (RunContent, RunProperties, Option<SourceSpan>) {
        (self.content, self.properties, self.origin)
    }

    pub(crate) const fn properties(&self) -> RunProperties {
        self.properties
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
