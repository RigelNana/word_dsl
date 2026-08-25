use crate::source::{SourceSpan, TextProvenance};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RunProperties {
    bold: bool,
    italic: bool,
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

    pub(crate) const fn is_bold(self) -> bool {
        self.bold
    }

    pub(crate) const fn is_italic(self) -> bool {
        self.italic
    }
}

pub(crate) struct Run {
    text: String,
    properties: RunProperties,
    provenance: TextProvenance,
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
            text,
            properties,
            provenance,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, RunProperties, TextProvenance, Option<SourceSpan>) {
        (self.text, self.properties, self.provenance, self.origin)
    }

    pub(crate) fn properties(&self) -> RunProperties {
        self.properties
    }

    pub(crate) fn append(&mut self, run: Self) {
        let output_start = self.text.len();
        self.text.push_str(&run.text);
        self.provenance.append_shifted(output_start, run.provenance);
        self.origin = match (self.origin, run.origin) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        };
    }
}
