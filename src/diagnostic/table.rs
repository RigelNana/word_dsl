use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn missing_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingTableArgument,
            message: format!("table requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTableArgument,
            message: format!("table argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_table_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedTableArgument,
            message: format!("table argument `{name}` is not supported"),
            primary_span,
            file: None,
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
            file: None,
        }
    }

    pub(crate) fn invalid_table_width_value(
        name: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidTableWidth,
            message: format!(
                "table width `{name}` must be `.auto`, a positive absolute `pt`, `mm`, `cm`, or `in` length, or a percentage from 0% through 100%, found `{found}`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_table_width_combination(reason: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidTableWidth,
            message: format!("table width configuration is invalid: {reason}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_table_columns(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyTableColumns,
            message: "table `columns` must contain at least one width".to_owned(),
            primary_span,
            file: None,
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
            file: None,
        }
    }

    pub(crate) fn duplicate_table_cell_field(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTableCellField,
            message: format!("table cell field `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_table_span(reason: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidTableSpan,
            message: format!("table cell span is invalid: {reason}"),
            primary_span,
            file: None,
        }
    }
}
