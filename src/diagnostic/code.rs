use super::*;
/// A stable machine-readable compiler diagnostic code.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DiagnosticCode {
    /// A required grammar token was absent.
    ExpectedSyntax,
    /// A token was not valid in its grammar context.
    UnexpectedSyntax,
    /// The source cannot be represented by the compiler's 32-bit offsets.
    SourceTooLarge,
    /// Document text contains a character forbidden by XML 1.0.
    InvalidXmlCharacter,
    /// A heading level was outside Word's supported outline range.
    InvalidHeadingLevel,
    /// A list kind was neither ordered nor unordered.
    InvalidListKind,
    /// A list start was outside Word's supported numbering range.
    InvalidListStart,
    /// A required fixed-table argument was absent.
    MissingTableArgument,
    /// A fixed-table argument appeared more than once.
    DuplicateTableArgument,
    /// A table argument belongs to a later unsupported capability slice.
    UnsupportedTableArgument,
    /// A table argument had the wrong value shape.
    InvalidTableArgument,
    /// A fixed table used a zero, negative, unsupported, or overflowing width.
    InvalidTableWidth,
    /// A fixed table declared no columns.
    EmptyTableColumns,
    /// A header or body row did not match the declared column count.
    TableColumnMismatch,
    /// A table-cell record field appeared more than once.
    DuplicateTableCellField,
    /// Semantic table spans could not form a rectangular Word grid.
    InvalidTableSpan,
    /// A string literal contained an invalid escape.
    InvalidStringEscape,
    /// A required inline-image argument was absent.
    MissingImageArgument,
    /// An inline-image argument appeared more than once.
    DuplicateImageArgument,
    /// An inline-image argument belongs to a later unsupported capability slice.
    UnsupportedImageArgument,
    /// An inline-image argument had the wrong value shape.
    InvalidImageArgument,
    /// An inline image used a zero, negative, unsupported, or overflowing dimension.
    InvalidImageSize,
    /// An injected asset store could not load an image source.
    AssetLoadFailed,
    /// Loaded image bytes were neither a supported PNG nor JPEG.
    UnsupportedImageFormat,
    /// A required field argument was absent.
    MissingFieldArgument,
    /// A field argument appeared more than once.
    DuplicateFieldArgument,
    /// A field argument had the wrong value shape or value.
    InvalidFieldArgument,
    /// A field argument is not supported by the selected field constructor.
    UnsupportedFieldArgument,
    /// An inline interpolation named no supported field constructor.
    UnsupportedFieldCall,
    /// More than one top-level metadata declaration was provided.
    DuplicateMetadata,
    /// A metadata property appeared more than once.
    DuplicateMetadataProperty,
    /// A metadata property had the wrong value shape or value.
    InvalidMetadataProperty,
    /// A metadata property belongs to a later unsupported capability slice.
    UnsupportedMetadataProperty,
    /// More than one top-level theme declaration was provided.
    DuplicateTheme,
    /// A theme property appeared more than once.
    DuplicateThemeProperty,
    /// A theme property had the wrong value shape or value.
    InvalidThemeProperty,
    /// Two paragraph styles declared the same name.
    DuplicateStyle,
    /// A style property appeared more than once.
    DuplicateStyleProperty,
    /// A style property had the wrong value shape or value.
    InvalidStyleProperty,
    /// A direct paragraph-formatting argument appeared more than once.
    DuplicateParagraphArgument,
    /// A direct paragraph-formatting argument had the wrong value shape or value.
    InvalidParagraphArgument,
    /// A paragraph argument is not supported by the current formatting contract.
    UnsupportedParagraphArgument,
    /// A paragraph referenced no declared style.
    UnknownStyle,
    /// A style kind belongs to a later capability slice.
    UnsupportedStyleKind,
    /// A section argument appeared more than once.
    DuplicateSectionArgument,
    /// A section argument had the wrong value shape or value.
    InvalidSectionArgument,
    /// A section argument belongs to a later unsupported capability slice.
    UnsupportedSectionArgument,
    /// Explicit sections and unscoped document blocks were mixed.
    MixedSectionContent,
    /// A compiler invariant failed without writing output.
    InternalInvariant,
}
impl DiagnosticCode {
    /// Returns the stable textual code used by CLI and JSON diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpectedSyntax => "WD1001",
            Self::UnexpectedSyntax => "WD1002",
            Self::SourceTooLarge => "WD1003",
            Self::InvalidStringEscape => "WD1101",
            Self::InvalidHeadingLevel => "WD1102",
            Self::InvalidListKind => "WD1103",
            Self::InvalidListStart => "WD1104",
            Self::MissingTableArgument => "WD1110",
            Self::DuplicateTableArgument => "WD1111",
            Self::InvalidTableArgument => "WD1112",
            Self::InvalidTableWidth => "WD1113",
            Self::EmptyTableColumns => "WD1114",
            Self::TableColumnMismatch => "WD1115",
            Self::DuplicateTableCellField => "WD1116",
            Self::InvalidTableSpan => "WD1117",
            Self::UnsupportedTableArgument => "WD4001",
            Self::MissingImageArgument => "WD1120",
            Self::DuplicateImageArgument => "WD1121",
            Self::InvalidImageArgument => "WD1122",
            Self::InvalidImageSize => "WD1123",
            Self::AssetLoadFailed => "WD3001",
            Self::UnsupportedImageArgument => "WD4002",
            Self::UnsupportedImageFormat => "WD4003",
            Self::MissingFieldArgument => "WD1130",
            Self::DuplicateFieldArgument => "WD1131",
            Self::InvalidFieldArgument => "WD1132",
            Self::UnsupportedFieldArgument => "WD4004",
            Self::UnsupportedFieldCall => "WD4005",
            Self::DuplicateMetadata => "WD1140",
            Self::DuplicateMetadataProperty => "WD1141",
            Self::InvalidMetadataProperty => "WD1142",
            Self::UnsupportedMetadataProperty => "WD4006",
            Self::DuplicateTheme => "WD1160",
            Self::DuplicateThemeProperty => "WD1161",
            Self::InvalidThemeProperty => "WD1162",
            Self::DuplicateStyle => "WD1170",
            Self::DuplicateStyleProperty => "WD1171",
            Self::InvalidStyleProperty => "WD1172",
            Self::UnknownStyle => "WD1173",
            Self::DuplicateParagraphArgument => "WD1180",
            Self::InvalidParagraphArgument => "WD1181",
            Self::UnsupportedParagraphArgument => "WD4009",
            Self::UnsupportedStyleKind => "WD4008",
            Self::DuplicateSectionArgument => "WD1150",
            Self::InvalidSectionArgument => "WD1151",
            Self::MixedSectionContent => "WD1152",
            Self::UnsupportedSectionArgument => "WD4007",
            Self::InvalidXmlCharacter => "WD5001",
            Self::InternalInvariant => "WD6001",
        }
    }
}
impl fmt::Display for DiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
