mod desugar;
mod document;
mod field;
mod inline;
mod metadata;
#[cfg(test)]
mod tests;

pub(crate) use desugar::SurfaceDesugar;
pub(crate) use document::{
    Block, ColumnCount, Document, Heading, Image, Length, LengthUnit, ListBlock, ListItem,
    ListKind, ListStart, OutlineLevel, PageSetup, PageSizePreset, Paragraph, Section, Table,
    TableCell, TableRow,
};
pub(crate) use field::{InlineFieldIntent, InlineFieldKind, TableOfContentsIntent, TocLevelRange};
pub(crate) use inline::{Inline, InlineSequence, TextFragment};
pub(crate) use metadata::{LanguageTag, Metadata};
