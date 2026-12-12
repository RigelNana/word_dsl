use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn duplicate_break_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateBreakArgument,
            message: format!("break argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_break_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidBreakArgument,
            message: format!("break argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_break_argument(
        directive: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedBreakArgument,
            message: format!("`@{directive}` argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_link_argument(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingLinkArgument,
            message: "link requires either `url` or `bookmark`".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_link_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateLinkArgument,
            message: format!("link argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_link_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidLinkArgument,
            message: format!("link argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_link_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedLinkArgument,
            message: format!("link argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_link(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyLink,
            message: "link must contain inline content".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn nested_link(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedLink,
            message: "links cannot be nested inside another link".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_symbol_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingSymbolArgument,
            message: format!("symbol requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_symbol_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSymbolArgument,
            message: format!("symbol argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_symbol_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidSymbolArgument,
            message: format!("symbol argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_symbol_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedSymbolArgument,
            message: format!("symbol argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }
}
