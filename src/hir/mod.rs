mod document;
mod inline;
mod lower;

pub(crate) use document::{Document, OutlineLevel, Paragraph, ParagraphRole};
pub(crate) use inline::{Inline, InlineSequence, TextFragment};
pub(crate) use lower::CoreLower;
