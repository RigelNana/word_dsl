use super::*;

impl Diagnostic {
    pub(crate) fn bibliography_load_failed(
        path: &str,
        reason: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::BibliographyLoadFailed,
            format!("failed to load bibliography `{path}`: {reason}"),
            primary_span,
        )
    }

    pub(crate) fn invalid_bibliography_syntax(detail: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::InvalidBibliographySyntax,
            detail.to_owned(),
            primary_span,
        )
    }

    pub(crate) fn duplicate_bibliography_key(detail: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::DuplicateBibliographyKey,
            detail.to_owned(),
            primary_span,
        )
    }

    pub(crate) fn unknown_citation_key(key: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::UnknownCitationKey,
            format!("citation key `{key}` was not found in any declared bibliography"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_bibliography_property(
        property: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::DuplicateBibliographyProperty,
            format!("duplicate bibliography property `{property}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_bibliography_property(
        property: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::InvalidBibliographyProperty,
            format!("invalid bibliography property `{property}`; expected {expected}"),
            primary_span,
        )
    }

    pub(crate) fn unsupported_bibliography_property(
        property: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::UnsupportedBibliographyProperty,
            format!("unsupported bibliography property `{property}`"),
            primary_span,
        )
    }

    pub(crate) fn missing_cite_argument(primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::MissingCiteArgument,
            "`@cite` requires at least one citation key".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn duplicate_cite_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::DuplicateCiteArgument,
            format!("duplicate `@cite` argument `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_cite_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::InvalidCiteArgument,
            format!("invalid `@cite` argument `{name}`; expected {expected}"),
            primary_span,
        )
    }

    pub(crate) fn unsupported_cite_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::UnsupportedCiteArgument,
            format!("unsupported `@cite` argument `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn missing_caption_argument(primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::MissingCaptionArgument,
            "`@caption` requires a caption kind (`.figure`, `.table`, `.equation`) or `seq` identifier".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn duplicate_caption_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::DuplicateCaptionArgument,
            format!("duplicate `@caption` argument `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_caption_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::InvalidCaptionArgument,
            format!("invalid `@caption` argument `{name}`; expected {expected}"),
            primary_span,
        )
    }

    pub(crate) fn unsupported_caption_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::UnsupportedCaptionArgument,
            format!("unsupported `@caption` argument `{name}`"),
            primary_span,
        )
    }
}
