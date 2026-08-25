use std::fmt;

use crate::source::SourceSpan;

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

/// One error with a stable code and a primary source span.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    code: DiagnosticCode,
    message: String,
    primary_span: SourceSpan,
}

impl Diagnostic {
    pub(crate) fn expected(expected: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::ExpectedSyntax,
            message: format!("expected {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unexpected(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnexpectedSyntax,
            message: format!("unexpected {found}"),
            primary_span,
        }
    }

    pub(crate) fn source_too_large() -> Self {
        Self {
            code: DiagnosticCode::SourceTooLarge,
            message: "source exceeds the 4 GiB offset limit".to_owned(),
            primary_span: SourceSpan::empty(0),
        }
    }

    pub(crate) fn invalid_xml_character(character: char, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidXmlCharacter,
            message: format!(
                "character U+{:04X} is not allowed in Word XML text",
                character as u32
            ),
            primary_span,
        }
    }

    pub(crate) fn invalid_heading_level(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidHeadingLevel,
            message: format!("heading level must be from 1 through 9, found `{found}`"),
            primary_span,
        }
    }

    pub(crate) fn invalid_list_kind(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListKind,
            message: format!("list kind must be `unordered` or `ordered`, found `{found}`"),
            primary_span,
        }
    }

    pub(crate) fn invalid_list_start(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListStart,
            message: format!(
                "ordered list start must be from 1 through 2147483647, found `{found}`"
            ),
            primary_span,
        }
    }

    pub(crate) fn invalid_unordered_list_start(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListStart,
            message: format!("unordered list does not accept `start`, found `{found}`"),
            primary_span,
        }
    }

    pub(crate) fn missing_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingTableArgument,
            message: format!("table requires `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTableArgument,
            message: format!("table argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedTableArgument,
            message: format!("table argument `{name}` is not supported by fixed-width tables"),
            primary_span,
        }
    }

    pub(crate) fn invalid_table_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidTableArgument,
            message: format!("table argument `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn invalid_table_width(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidTableWidth,
            message: format!(
                "table column width must be a positive absolute `pt`, `mm`, `cm`, or `in` length representable in twips, found `{found}`"
            ),
            primary_span,
        }
    }

    pub(crate) fn empty_table_columns(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyTableColumns,
            message: "table `columns` must contain at least one width".to_owned(),
            primary_span,
        }
    }

    pub(crate) fn table_column_mismatch(
        row_kind: &str,
        expected: usize,
        found: usize,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::TableColumnMismatch,
            message: format!(
                "table {row_kind} must contain exactly {expected} cells, found {found}"
            ),
            primary_span,
        }
    }

    pub(crate) fn invalid_string_escape(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidStringEscape,
            message: format!("invalid string escape `{found}`"),
            primary_span,
        }
    }

    pub(crate) fn internal_invariant(message: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InternalInvariant,
            message: message.to_owned(),
            primary_span,
        }
    }

    /// Returns the stable diagnostic code.
    pub const fn code(&self) -> DiagnosticCode {
        self.code
    }

    /// Returns the human-readable error message.
    pub fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn missing_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingImageArgument,
            message: format!("image requires `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateImageArgument,
            message: format!("image argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedImageArgument,
            message: format!("image argument `{name}` is not supported by inline images"),
            primary_span,
        }
    }

    pub(crate) fn invalid_image_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidImageArgument,
            message: format!("image argument `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn invalid_image_size(
        dimension: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidImageSize,
            message: format!(
                "image {dimension} must be a positive absolute `pt`, `mm`, `cm`, or `in` length representable in EMU, found `{found}`"
            ),
            primary_span,
        }
    }

    pub(crate) fn asset_load_failed(source: &str, detail: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::AssetLoadFailed,
            message: format!("failed to load image asset `{source}`: {detail}"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_image_format(source: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedImageFormat,
            message: format!("image asset `{source}` must contain PNG or JPEG bytes"),
            primary_span,
        }
    }
    pub(crate) fn missing_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::MissingFieldArgument,
            message: format!("field `{constructor}` requires `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateFieldArgument,
            message: format!("field `{constructor}` argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_field_argument(
        constructor: &str,
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidFieldArgument,
            message: format!("field `{constructor}` argument `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedFieldArgument,
            message: format!("field `{constructor}` does not support argument `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_field_call(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedFieldCall,
            message: format!(
                "unsupported field call `{found}`; expected `word.page_number()` or `word.page_count()`"
            ),
            primary_span,
        }
    }

    pub(crate) fn duplicate_metadata(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateMetadata,
            message: "metadata may be declared only once".to_owned(),
            primary_span,
        }
    }

    pub(crate) fn duplicate_metadata_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateMetadataProperty,
            message: format!("metadata property `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_metadata_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidMetadataProperty,
            message: format!("metadata property `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_metadata_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedMetadataProperty,
            message: format!("metadata property `{name}` is not supported"),
            primary_span,
        }
    }
    pub(crate) fn duplicate_theme(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTheme,
            message: "theme may be declared only once".to_owned(),
            primary_span,
        }
    }

    pub(crate) fn duplicate_theme_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateThemeProperty,
            message: format!("theme property `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_theme_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidThemeProperty,
            message: format!("theme property `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateStyle,
            message: format!("paragraph style `{name}` may be declared only once"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_style_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateStyleProperty,
            message: format!("style property `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_style_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidStyleProperty,
            message: format!("style property `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unknown_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownStyle,
            message: format!("unknown paragraph style `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_style_kind(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedStyleKind,
            message: format!("style kind `{name}` is not supported; expected `paragraph`"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_section_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSectionArgument,
            message: format!("section argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_section_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidSectionArgument,
            message: format!("section argument `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_section_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedSectionArgument,
            message: format!("section argument `{name}` is not supported"),
            primary_span,
        }
    }

    pub(crate) fn mixed_section_content(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MixedSectionContent,
            message: "document blocks cannot be mixed with explicit sections".to_owned(),
            primary_span,
        }
    }

    /// Returns the primary source range.
    pub const fn primary_span(&self) -> SourceSpan {
        self.primary_span
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}
