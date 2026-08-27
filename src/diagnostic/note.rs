use super::*;

impl Diagnostic {
    pub(crate) fn missing_note_argument(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingNoteArgument,
            message: "note requires `kind: footnote` or `kind: endnote`".to_owned(),
            primary_span,
        }
    }

    pub(crate) fn duplicate_note_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateNoteArgument,
            message: format!("note argument `{name}` may appear only once"),
            primary_span,
        }
    }

    pub(crate) fn invalid_note_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidNoteArgument,
            message: format!("note argument `{name}` must be {expected}"),
            primary_span,
        }
    }

    pub(crate) fn unsupported_note_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedNoteArgument,
            message: format!("note does not support argument `{name}`"),
            primary_span,
        }
    }

    pub(crate) fn empty_note(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyNote,
            message: "note body must contain at least one block".to_owned(),
            primary_span,
        }
    }

    pub(crate) fn note_in_unsupported_story(story: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NoteInUnsupportedStory,
            message: format!("notes are not allowed in {story}"),
            primary_span,
        }
    }

    pub(crate) fn nested_note(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedNote,
            message: "a note body cannot contain another note".to_owned(),
            primary_span,
        }
    }
}
