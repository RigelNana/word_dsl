use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn duplicate_header_footer_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateHeaderFooterArgument,
            message: format!("{constructor} argument `{name}` may appear only once"),
            primary_span,
            file: None,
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
                "{constructor} argument `{name}` must be `.default`, `.first`, or `.even`, found `{found}`"
            ),
            primary_span,
            file: None,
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
            file: None,
        }
    }

    pub(crate) fn duplicate_header_footer(
        constructor: &str,
        kind: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateHeaderFooter,
            message: format!("section may define @{constructor}(.{kind}) only once"),
            primary_span,
            file: None,
        }
    }
}
