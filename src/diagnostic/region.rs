use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn missing_header_footer_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::MissingHeaderFooterArgument,
            message: format!("{constructor} requires `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_header_footer_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateHeaderFooterArgument,
            message: format!("{constructor} argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_header_footer_argument(
        constructor: &str,
        name: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidHeaderFooterArgument,
            message: format!(
                "{constructor} argument `{name}` must be `default`, `first`, or `even`, found `{found}`"
            ),
            primary_span,
        }
    }

    pub(crate) fn unsupported_header_footer_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedHeaderFooterArgument,
            message: format!("{constructor} argument `{name}` is not supported"),
            primary_span,
        }
    }

    pub(crate) fn duplicate_header_footer(
        constructor: &str,
        kind: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateHeaderFooter,
            message: format!("section may define {constructor}(kind: {kind}) only once"),
            primary_span,
        }
    }

    pub(crate) fn empty_header_footer(constructor: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyHeaderFooter,
            message: format!("{constructor} must contain at least one block"),
            primary_span,
        }
    }
}
