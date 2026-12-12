mod bookmark;
mod comment;
mod content_control;
mod document;
mod field;
mod image;
mod lower;
mod metadata;
mod note;
mod numbering;
mod paragraph;
mod revision;
mod run;
mod story;
mod style;
mod table;
#[cfg(test)]
mod tests;
mod textbox;

pub(crate) use bookmark::{
    BookmarkCatalog, BookmarkSymbol, HyperlinkTarget, MirBookmarkId, RangeEvent, RangeEventKind,
    WordHyperlink,
};
pub(crate) use comment::{Comment, CommentAuthor, CommentCatalog, MirCommentId};
pub(crate) use content_control::{
    WordChoiceItem, WordContentControl, WordContentControlAppearance, WordContentControlId,
    WordContentControlKind, WordContentControlLock, WordContentControlProperties,
    WordCustomXmlStore, WordCustomXmlStoreCatalog, WordCustomXmlStoreId, WordDataBinding,
};
pub(crate) use document::{
    Block, Document, DocumentParts, Paragraph, ParagraphProperties, Section, SectionBreakKind,
    SectionPropertiesPlan, Twips, WordColumnPlan, WordDocumentGrid, WordDocumentGridType,
    WordLineNumberCountBy, WordLineNumberRestart, WordLineNumberStart, WordLineNumberingPlan,
    WordOutlineLevel, WordPageMargins, WordPageNumberFormat, WordPageNumberStart,
    WordPageNumberingPlan, WordPageOrientation, WordPagePlan, WordPageSize,
};
pub(crate) use field::{
    FieldInstruction, FieldRepresentation, TocOptions, WordFieldPlan, WordReferenceMode,
    WordSeqFormat, WordStyleRefTarget,
};
pub(crate) use image::{
    AlternativeText, DrawingParagraph, Emu, EmuSize, ImageFormat, ImageResourceCatalog,
    ImageResourceId, InlineDrawing, PixelDimensions, WordImageAlignment,
};
pub(crate) use lower::HirLower;
pub(crate) use metadata::{
    CorePropertiesPlan, LanguageTag, PropertyText, WordDocumentSettings, WordMathSettings,
    WordPunctuationCompression,
};
pub(crate) use note::{MirNoteId, Note, NoteCatalog, NoteKind, NoteReference};
pub(crate) use numbering::{
    HeadingNumberingBinding, NumberingCatalog, NumberingDefinitionId, NumberingInstanceId,
    NumberingLevel, NumberingLevelOverride, NumberingReference, WordNumberingAlignment,
    WordNumberingFormat, WordNumberingIndentation, WordNumberingLevel, WordNumberingLevelParts,
    WordNumberingRestart, WordNumberingSuffix,
};
pub(crate) use paragraph::{
    WordBorderSize, WordBorderSpace, WordBorderStyle, WordHyphenation, WordLineNumbering,
    WordLineSpacing, WordParagraphBorder, WordParagraphBorders, WordParagraphColor,
    WordParagraphDirection, WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination,
    WordParagraphShading, WordParagraphSpacing, WordParagraphTypography, WordShadingPattern,
    WordTabAlignment, WordTabLeader, WordTabStop, WordTextAlignment, WordTextDirection,
};
pub(crate) use revision::{MirRevisionId, Revision, RevisionCatalog, RevisionKind};
pub(crate) use run::{
    MirMath, Run, RunContent, RunProperties, WordBreakClear, WordBreakKind, WordSymbol,
};
pub(crate) use story::{
    HeaderFooterReferences, HeaderFooterSlot, Story, StoryArena, StoryBinding, StoryId, StoryKind,
};
pub(crate) use style::{
    BuiltinParagraphStyle, ParagraphStyleReference, WordBaselineOffset, WordBaselinePosition,
    WordBuiltinParagraphStyleOverride, WordCharSpacing, WordCharacterStyle, WordCharacterStyleId,
    WordCharacterStyleProperties, WordColor, WordColorIntent, WordEmphasisMark, WordFitText,
    WordFontFamilyIntent, WordFontFamilyPlan, WordFontScalePercent, WordFontSize,
    WordHighlightColor, WordKerning, WordParagraphAlignment, WordParagraphStyle,
    WordParagraphStyleBase, WordParagraphStyleId, WordParagraphStyleProperties, WordStyleCatalog,
    WordStyleFont, WordTheme, WordUnderlineColor, WordUnderlineStyle,
};
pub(crate) use table::{
    CellOccupancy, PercentFiftieths, Table, TableCell, TableCellId, TableGrid, TableRow,
    WordTableAlignment, WordTableBorders, WordTableCellBorders, WordTableCellFormat,
    WordTableCellMargins, WordTableCellVerticalAlignment, WordTableDirection, WordTableFormat,
    WordTableLayout, WordTableRowFormat, WordTableRowHeight, WordTableWidth, WordVerticalMerge,
};
pub(crate) use textbox::{
    Textbox, WordHorizontalRelativeTo, WordTextboxBorder, WordTextboxFill, WordTextboxMargins,
    WordTextboxTextDirection, WordTextboxVerticalAlignment, WordTextboxWrap,
    WordVerticalRelativeTo,
};
