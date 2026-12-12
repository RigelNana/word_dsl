use super::*;

impl Diagnostic {
    pub(crate) fn unsupported_note_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedNoteArgument,
            message: format!("note does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_note(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyNote,
            message: "note body must contain at least one block".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn note_in_unsupported_story(story: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NoteInUnsupportedStory,
            message: format!("notes are not allowed in {story}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn nested_note(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedNote,
            message: "a note body cannot contain another note".to_owned(),
            primary_span,
            file: None,
        }
    }
}
