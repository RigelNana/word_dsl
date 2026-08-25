mod document;
mod lower;
mod numbering;
mod run;
#[cfg(test)]
mod tests;

pub(crate) use document::{
    BuiltinParagraphStyle, Document, Paragraph, ParagraphProperties, Section, Story,
    WordStyleCatalog,
};
pub(crate) use lower::HirLower;
pub(crate) use numbering::{NumberingCatalog, NumberingKind, NumberingReference};
pub(crate) use run::{Run, RunProperties};
