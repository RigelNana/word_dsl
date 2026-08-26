mod desugar;
mod document;
mod field;
mod inline;
mod metadata;
mod paragraph;
mod style;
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
pub(crate) use paragraph::{
    LineSpacing, ParagraphFormat, ParagraphIndentation, ParagraphPagination, ParagraphSpacing,
    TabAlignment, TabLeader, TabStop,
};
pub(crate) use style::{
    BaselinePosition, ColorIntent, EmphasisMark, FontFamilyIntent, FontProperties, FontSize,
    ParagraphAlignment, ParagraphStyle, ParagraphStyleBase, ParagraphStyleId,
    ParagraphStyleProperties, RgbColor, StyleCatalog, Theme, UnderlineStyle,
};
