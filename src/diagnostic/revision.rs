use super::*;

impl Diagnostic {
    pub(crate) fn missing_revision_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingRevisionArgument,
            message: format!("revision requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_revision_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateRevisionArgument,
            message: format!("revision argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_revision_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidRevisionArgument,
            message: format!("revision argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_revision_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedRevisionArgument,
            message: format!("revision does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_revision(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyRevision,
            message: "revision must contain inline content".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn revision_in_unsupported_story(story: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::RevisionInUnsupportedStory,
            message: format!("revision ranges are not supported in {story}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn nested_revision(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedRevision,
            message: "revision ranges cannot be nested".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_revision_content(content: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedRevisionContent,
            message: format!("revision content does not support {content}"),
            primary_span,
            file: None,
        }
    }
}
