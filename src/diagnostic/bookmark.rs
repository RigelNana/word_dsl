use super::*;

impl Diagnostic {
    pub(crate) fn missing_bookmark_argument(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingBookmarkArgument,
            message: "bookmark requires `name`".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_bookmark_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateBookmarkArgument,
            message: format!("bookmark argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_bookmark_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidBookmarkArgument,
            message: format!("bookmark argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_bookmark(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyBookmark,
            message: "bookmark must contain inline content".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_bookmark(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateBookmark,
            message: format!("bookmark `{name}` was declared more than once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn undefined_bookmark(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UndefinedBookmark,
            message: format!("bookmark `{name}` is not declared"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_bookmark_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedBookmarkArgument,
            message: format!("bookmark does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn bookmark_in_unsupported_story(story: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::BookmarkInUnsupportedStory,
            message: format!("bookmark ranges are not supported in {story}"),
            primary_span,
            file: None,
        }
    }
}
