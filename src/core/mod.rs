mod desugar;
mod document;
mod field;
mod inline;
mod metadata;
mod paragraph;
mod style;
mod table;
#[cfg(test)]
mod tests;

pub(crate) use desugar::SurfaceDesugar;
pub(crate) use document::{
    Block, ColumnCount, Document, Heading, Image, Length, LengthUnit, ListBlock, ListItem,
    ListKind, ListStart, OutlineLevel, PageSetup, PageSizePreset, Paragraph, Section,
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
pub(crate) use table::{Table, TableCell, TableLayout, TableRow, TableWidth};
