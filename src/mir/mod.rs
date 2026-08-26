mod document;
mod field;
mod image;
mod lower;
mod metadata;
mod numbering;
mod paragraph;
mod run;
mod style;
mod table;
#[cfg(test)]
mod tests;

pub(crate) use document::{
    Block, Document, Paragraph, ParagraphProperties, Section, SectionBreakKind,
    SectionPropertiesPlan, Story, Twips, WordColumnPlan, WordPageMargins, WordPagePlan,
    WordPageSize,
};
pub(crate) use field::{FieldInstruction, FieldRepresentation, TocOptions, WordFieldPlan};
pub(crate) use image::{
    AlternativeText, DrawingParagraph, Emu, EmuSize, ImageFormat, ImageResourceCatalog,
};
pub(crate) use lower::HirLower;
pub(crate) use metadata::{CorePropertiesPlan, LanguageTag, PropertyText};
pub(crate) use numbering::{NumberingCatalog, NumberingKind, NumberingReference};
pub(crate) use paragraph::{
    WordLineSpacing, WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination,
    WordParagraphSpacing, WordTabAlignment, WordTabLeader, WordTabStop,
};
pub(crate) use run::{Run, RunContent, RunProperties};
pub(crate) use style::{
    BuiltinParagraphStyle, ParagraphStyleReference, WordBaselinePosition, WordColor,
    WordColorIntent, WordEmphasisMark, WordFontFamilyIntent, WordFontSize, WordParagraphAlignment,
    WordParagraphStyle, WordParagraphStyleBase, WordParagraphStyleId, WordParagraphStyleProperties,
    WordStyleCatalog, WordStyleFont, WordTheme, WordUnderlineStyle,
};
pub(crate) use table::{
    CellOccupancy, PercentFiftieths, Table, TableCell, TableCellId, TableGrid, TableRow,
    WordTableLayout, WordTableWidth, WordVerticalMerge,
};
