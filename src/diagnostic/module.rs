use super::*;

impl Diagnostic {
    pub(crate) fn module_load_failed(path: &str, detail: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::ModuleLoadFailed,
            format!("failed to load module `{path}`: {detail}"),
            primary_span,
        )
    }

    pub(crate) fn module_cycle(chain: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::ModuleCycle,
            format!("circular module dependency detected: {chain}"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_import_alias(alias: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::DuplicateImportAlias,
            format!("import alias `{alias}` is already declared in this module"),
            primary_span,
        )
    }

    pub(crate) fn invalid_import_alias(alias: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::InvalidImportAlias,
            format!("import alias `{alias}` conflicts with a reserved namespace"),
            primary_span,
        )
    }

    pub(crate) fn module_budget_exceeded(limit: usize, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::ModuleBudgetExceeded,
            format!("module graph exceeds the limit of {limit} unique modules"),
            primary_span,
        )
    }

    pub(crate) fn module_depth_exceeded(limit: usize, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::ModuleDepthExceeded,
            format!("module dependency depth exceeds the limit of {limit}"),
            primary_span,
        )
    }

    pub(crate) fn conflicting_imported_declaration(
        kind: &str,
        first_file: &str,
        second_file: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::ConflictingImportedDeclaration,
            format!(
                "conflicting `{kind}` declarations imported from `{first_file}` and `{second_file}`; declare `{kind}` locally to override"
            ),
            primary_span,
        )
    }

    pub(crate) fn duplicate_preset(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::DuplicatePreset,
            format!("preset `{name}` may be declared only once in a module"),
            primary_span,
        )
    }

    pub(crate) fn invalid_preset_kind(found: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::InvalidPresetKind,
            format!("preset kind must be `page` or `doc_grid`, found `{found}`"),
            primary_span,
        )
    }

    pub(crate) fn unknown_preset(
        reference: &str,
        expected_kind: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::make(
            DiagnosticCode::UnknownPreset,
            format!("unknown `{expected_kind}` preset `{reference}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_include_argument(expected: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::InvalidIncludeArgument,
            format!("include directive expects {expected}"),
            primary_span,
        )
    }

    pub(crate) fn children_outside_component(primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::ChildrenOutsideComponent,
            "`@children` may only appear inside a `blocks` component body".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn unexpected_component_body(name: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::UnexpectedComponentBody,
            format!("callable `{name}` does not accept a `{{ ... }}` block body"),
            primary_span,
        )
    }

    pub(crate) fn unknown_import_alias(alias: &str, primary_span: SourceSpan) -> Self {
        Self::make(
            DiagnosticCode::UnknownImportAlias,
            format!("unknown import alias `{alias}`"),
            primary_span,
        )
    }
}
