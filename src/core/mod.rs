mod bookmark;
mod comment;
mod content_control;
mod desugar;
mod document;
mod field;
mod inline;
mod metadata;
mod note;
mod numbering;
mod paragraph;
mod region;
mod revision;
mod style;
mod table;
#[cfg(test)]
mod tests;

pub(crate) use bookmark::{Bookmark, BookmarkCatalog, BookmarkName};
pub(crate) use comment::{Comment, CommentAuthor, CommentCatalog, CommentRange};
pub(crate) use content_control::{
    BlockContentControl, ChoiceItem, ContentControlAppearance, ContentControlKind,
    ContentControlLock, ContentControlProperties, CustomXmlCatalog, CustomXmlStore,
    CustomXmlStoreId, DataBinding, InlineContentControl,
};
pub(crate) use desugar::SurfaceDesugar;
pub(crate) use document::{
    Block, BlockBreakKind, ColumnCount, ColumnLayout, Document, DocumentGrid, DocumentGridType,
    DocumentParts, Heading, Image, ImageAlignment, ImageSizeSpec, Length, LengthUnit,
    LineNumberCountBy, LineNumberRestart, LineNumberStart, LineNumbering, ListBlock, ListConfig,
    ListEntry, ListItem, ListItemBody, ListKind, ListStart, OutlineLevel, PageMargins,
    PageNumberFormat, PageNumberStart, PageNumbering, PageOrientation, PageSetup, PageSetupParts,
    PageSize, PageSizePreset, Paragraph, Section, SectionBreakType, SectionFormat, SignedLength,
    Textbox, TextboxBorder, TextboxFill, TextboxHorizontalRelativeTo, TextboxMargins,
    TextboxTextDirection, TextboxVerticalAlignment, TextboxVerticalRelativeTo, TextboxWrap,
};
pub(crate) use field::{
    InlineFieldIntent, InlineFieldKind, StyleRefTarget, TableOfContentsIntent, TocLevelRange,
};
pub(crate) use inline::{
    BreakClear, Hyperlink, Inline, InlineBreakKind, InlineImage, InlineSequence, InlineSymbol,
    LinkTarget, TextFragment,
};
pub(crate) use metadata::{DocumentSettings, LanguageTag, Metadata, PunctuationCompression};
pub(crate) use note::{Note, NoteCatalog, NoteKind, NoteReference};
pub(crate) use numbering::{
    NumberingAlignment, NumberingCatalog, NumberingDefinition, NumberingFormat, NumberingId,
    NumberingLevelParts, NumberingLevelSpec, NumberingRestart, NumberingSuffix,
};
pub(crate) use paragraph::{
    BorderSize, BorderSpace, BorderStyle, CharacterIndent, HyphenationMode,
    LineNumbering as ParagraphLineNumbering, LineSpacing, LineUnitSpacing, ParagraphBorder,
    ParagraphBorders, ParagraphColor, ParagraphDirection, ParagraphFormat, ParagraphIndentation,
    ParagraphOutlineLevel, ParagraphPagination, ParagraphShading, ParagraphSpacing,
    ParagraphTextDirection, ParagraphTypography, ShadingPattern, TabAlignment, TabLeader, TabStop,
    TextAlignment,
};
pub(crate) use region::{HeaderFooterKind, HeaderFooterRegion, HeaderFooterSlot};
pub(crate) use revision::{Revision, RevisionCatalog, RevisionKind, RevisionRange};
pub(crate) use style::{
    BaselineOffset, BaselinePosition, BuiltinParagraphStyleOverride, CharSpacing, CharacterStyle,
    CharacterStyleId, CharacterStyleProperties, ColorIntent, EmphasisMark, FitWidth,
    FontFamilyIntent, FontFamilyPlan, FontProperties, FontScalePercent, FontSize, HighlightColor,
    Kerning, ParagraphAlignment, ParagraphStyle, ParagraphStyleBase, ParagraphStyleId,
    ParagraphStyleProperties, RgbColor, StyleCatalog, Theme, UnderlineColor, UnderlineStyle,
};
pub(crate) use table::{
    Table, TableAlignment, TableBorders, TableCell, TableCellBorders, TableCellFormat,
    TableCellMargins, TableCellVerticalAlignment, TableDirection, TableFormat, TableLayout,
    TableRow, TableRowFormat, TableRowHeight, TableWidth,
};
