mod desugar;
mod document;
mod inline;
#[cfg(test)]
mod tests;

pub(crate) use desugar::SurfaceDesugar;
pub(crate) use document::{
    Block, Document, Heading, Image, Length, LengthUnit, ListBlock, ListItem, ListKind, ListStart,
    OutlineLevel, Paragraph, Section, Table, TableCell, TableRow,
};
pub(crate) use inline::{Inline, InlineSequence, TextFragment};
