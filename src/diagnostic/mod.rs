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
    /// A compiler invariant failed without writing output.
    InternalInvariant,
}

impl DiagnosticCode {
    /// Returns the stable textual code used by CLI and JSON diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpectedSyntax => "WDSL0001",
            Self::UnexpectedSyntax => "WDSL0002",
            Self::SourceTooLarge => "WDSL0003",
            Self::InvalidXmlCharacter => "WDSL0004",
            Self::InvalidHeadingLevel => "WDSL0005",
            Self::InvalidListKind => "WDSL0006",
            Self::InvalidListStart => "WDSL0007",
            Self::MissingTableArgument => "WDSL0008",
            Self::DuplicateTableArgument => "WDSL0009",
            Self::UnsupportedTableArgument => "WDSL0010",
            Self::InvalidTableArgument => "WDSL0011",
            Self::InvalidTableWidth => "WDSL0012",
            Self::EmptyTableColumns => "WDSL0013",
            Self::TableColumnMismatch => "WDSL0014",
            Self::InvalidStringEscape => "WDSL0015",
            Self::InternalInvariant => "WDSL9001",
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
