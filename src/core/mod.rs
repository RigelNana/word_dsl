mod desugar;
mod document;
mod inline;
#[cfg(test)]
mod tests;

pub(crate) use desugar::SurfaceDesugar;
pub(crate) use document::{
    Block, Document, Heading, ListBlock, ListItem, ListKind, ListStart, OutlineLevel, Paragraph,
    Section,
};
pub(crate) use inline::{Inline, InlineSequence, TextFragment};
