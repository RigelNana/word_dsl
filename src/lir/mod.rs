use crate::source::{DocumentSyntaxOrigin, SourceSpan};
use std::error::Error;
use std::fmt;

mod bookmark;
mod comment;
mod core_properties;
mod custom_xml;
mod document;
mod field;
mod header_footer;
mod image;
mod math;
mod note;
mod numbering;
mod package;
mod paragraph;
mod range;
mod revision;
mod run;
mod sdt;
mod section;
mod settings;
mod style;
mod table;
mod text;
mod textbox;

pub(crate) use bookmark::{WordBookmark, WordBookmarkId, WordBookmarkName};
pub(crate) use comment::{WordComment, WordCommentId, WordComments};
pub(crate) use core_properties::{CoreProperties, LanguageTag};
pub use custom_xml::WordCustomXmlStore;
pub(crate) use custom_xml::WordCustomXmlStoreHandle;
pub(crate) use document::DocumentBlock;
pub use document::WordDocument;
pub(crate) use document::blocks_mce_namespaces;
pub(crate) use field::{FieldRepresentation, WordField, WordReferenceMode, WordSeqFormat};
pub(crate) use header_footer::{
    HeaderFooterHandle, HeaderFooterKind, HeaderFooterPart, HeaderFooterReference, HeaderFooterSlot,
};
pub use image::{Emu, EmuSize, InlineImage};
pub(crate) use image::{ImageFormat, ImageHandle, WordImage, WordImageAlignment};
pub(crate) use math::{
    OmmlBarPosition, OmmlFractionType, OmmlMatrixAlign, OmmlNode, OmmlRun, OmmlScript, OmmlStyle,
    WordMath, WordMathAlignment, WordMathBreakBinary, WordMathBreakBinarySub,
    WordMathLimitLocation, WordMathSettings,
};
pub(crate) use note::{NoteReference, WordNote, WordNoteBody, WordNoteId, WordNoteKind, WordNotes};
pub(crate) use numbering::{
    AbstractNumberId, AbstractNumbering, HeadingNumberingBinding, NumberId, NumberingInstance,
    NumberingLevel, NumberingLevelOverride, NumberingReference, WordNumbering,
    WordNumberingAlignment, WordNumberingFormat, WordNumberingIndentation, WordNumberingLevel,
    WordNumberingLevelParts, WordNumberingRestart, WordNumberingSuffix,
};
pub use package::PackagePlan;
pub(crate) use package::{
    Part, PartBody, PartId, PartKind, RelationshipSource, RelationshipTarget, SourcePackageParts,
    WordCustomXmlProperties,
};
pub(crate) use paragraph::{
    WordBorderSize, WordBorderSpace, WordBorderStyle, WordHyphenation, WordLineNumbering,
    WordLineSpacing, WordParagraphBorder, WordParagraphBorders, WordParagraphColor,
    WordParagraphDirection, WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination,
    WordParagraphShading, WordParagraphSpacing, WordParagraphTypography, WordShadingPattern,
    WordTabAlignment, WordTabLeader, WordTabStop, WordTextAlignment, WordTextDirection,
};
pub(crate) use range::{RangeMarker, RangeMarkerKind, WordHyperlink, WordHyperlinkTarget};
pub(crate) use revision::{WordRevision, WordRevisionId, WordRevisionKind};
pub use run::{Paragraph, Run};
pub(crate) use run::{
    ParagraphProperties, WordBreak, WordBreakClear, WordOutlineLevel, WordSymbol,
};
pub(crate) use sdt::{MceNamespaces, WordContentControlAppearance, WordContentControlLock};
pub use sdt::{
    WordChoiceItem, WordContentControl, WordContentControlKind, WordContentControlProperties,
    WordDataBinding,
};
pub(crate) use section::{
    DocumentGrid, DocumentGridType, LineNumberRestart, LineNumbering, PageMargins,
    PageNumberFormat, PageNumbering, PageOrientation, PageProperties, PageSize, SectionBreakKind,
    SectionColumns, SectionProperties,
};
pub(crate) use settings::{WordPunctuationCompression, WordSettings, WordSettingsParts};
pub(crate) use style::{
    BuiltinParagraphStyle, ParagraphStyleReference, RgbColor, WordBaselineOffset,
    WordBaselinePosition, WordCharSpacing, WordCharacterStyle, WordCharacterStyleId,
    WordCharacterStyleProperties, WordColorIntent, WordDefaultLanguages, WordEmphasisMark,
    WordFitText, WordFontFamilyIntent, WordFontFamilyPlan, WordFontScalePercent, WordFontSize,
    WordHighlightColor, WordKerning, WordParagraphAlignment, WordParagraphStyle,
    WordParagraphStyleId, WordParagraphStyleProperties, WordStyleFont, WordStyles, WordTheme,
    WordUnderlineColor, WordUnderlineStyle,
};
pub(crate) use table::{
    PercentFiftieths, Table, TableCell, TableGrid, TableRow, Twips, WordTableAlignment,
    WordTableBorders, WordTableCellBorders, WordTableCellFormat, WordTableCellMargins,
    WordTableCellVerticalAlignment, WordTableDirection, WordTableFormat, WordTableLayout,
    WordTableRowFormat, WordTableRowHeight, WordTableWidth, WordVerticalMerge,
};
pub use text::{InvalidText, Text};
pub use textbox::WordTextbox;
pub(crate) use textbox::{
    WordBodyMargins, WordHorizontalRelativeTo, WordTextboxBorder, WordTextboxFill,
    WordTextboxTextDirection, WordTextboxVerticalAlignment, WordTextboxWrap,
    WordVerticalRelativeTo, WordWrapMargins,
};
