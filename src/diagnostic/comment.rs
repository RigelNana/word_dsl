use super::*;

impl Diagnostic {
    pub(crate) fn missing_comment_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingCommentArgument,
            message: format!("comment requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_comment_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateCommentArgument,
            message: format!("comment argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_comment_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidCommentArgument,
            message: format!("comment argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_comment_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedCommentArgument,
            message: format!("comment does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_comment_anchor(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyCommentAnchor,
            message: "comment anchor must contain inline content".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_comment_body(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyCommentBody,
            message: "comment body must contain at least one block".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn comment_in_unsupported_story(story: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::CommentInUnsupportedStory,
            message: format!("comment ranges are not supported in {story}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn nested_comment(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedComment,
            message: "comment ranges cannot be nested".to_owned(),
            primary_span,
            file: None,
        }
    }
}
