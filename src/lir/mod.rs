use crate::source::{DocumentSyntaxOrigin, SourceSpan};
use std::borrow::Cow;
use std::error::Error;
use std::fmt;

mod core_properties;
mod document;
mod field;
mod image;
mod numbering;
mod package;
mod paragraph;
mod run;
mod section;
mod settings;
mod style;
mod table;
mod text;

pub(crate) use core_properties::{CoreProperties, LanguageTag};
pub(crate) use document::DocumentBlock;
pub use document::WordDocument;
pub(crate) use field::{FieldRepresentation, WordField};
pub use image::{Emu, EmuSize, InlineImage};
pub(crate) use image::{ImageFormat, ImageHandle, WordImage};
pub(crate) use numbering::{
    AbstractNumberId, AbstractNumbering, NumberId, NumberingInstance, NumberingKind,
    NumberingLevel, NumberingReference, WordNumbering,
};
pub use package::PackagePlan;
pub(crate) use package::{
    Part, PartBody, PartId, PartKind, RelationshipSource, RelationshipTarget, SourcePackageParts,
};
pub(crate) use paragraph::{
    WordLineSpacing, WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination,
    WordParagraphSpacing, WordTabAlignment, WordTabLeader, WordTabStop,
};
pub use run::{Paragraph, Run};
pub(crate) use run::{ParagraphProperties, WordOutlineLevel};
pub(crate) use section::{
    PageMargins, PageProperties, PageSize, SectionBreakKind, SectionColumns, SectionProperties,
};
pub(crate) use settings::WordSettings;
pub(crate) use style::{
    BuiltinParagraphStyle, ParagraphStyleReference, RgbColor, WordBaselinePosition,
    WordColorIntent, WordEmphasisMark, WordFontFamilyIntent, WordFontSize, WordParagraphAlignment,
    WordParagraphStyle, WordParagraphStyleId, WordParagraphStyleProperties, WordStyleFont,
    WordStyles, WordTheme, WordUnderlineStyle,
};
pub(crate) use table::{
    PercentFiftieths, Table, TableCell, TableGrid, TableRow, Twips, WordTableLayout,
    WordTableWidth, WordVerticalMerge,
};
pub use text::{InvalidText, Text};
