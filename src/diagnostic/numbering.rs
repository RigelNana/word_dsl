use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn duplicate_numbering(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateNumbering,
            message: format!("numbering `{name}` may be declared only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_numbering_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateNumberingProperty,
            message: format!("numbering property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_numbering_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidNumberingProperty,
            message: format!("numbering property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_numbering_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedNumberingProperty,
            message: format!("numbering property `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_numbering(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownNumbering,
            message: format!("numbering `{name}` is not declared"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_heading_numbering(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateHeadingNumbering,
            message: "only one numbering declaration may enable `apply_to_headings: true`"
                .to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_list_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateListArgument,
            message: format!("list argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_list_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidListArgument,
            message: format!("list argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_list_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedListArgument,
            message: format!("list argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_list_id(id: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateListId,
            message: format!("list id `{id}` may be declared only once in a story"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_list_id(id: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownListId,
            message: format!(
                "list continuation id `{id}` does not match an earlier list in this story"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn list_depth_exceeded(
        level: usize,
        max_levels: usize,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::ListDepthExceeded,
            message: format!(
                "nested list depth {} exceeds the maximum of {} levels",
                level + 1,
                max_levels
            ),
            primary_span,
            file: None,
        }
    }
}
