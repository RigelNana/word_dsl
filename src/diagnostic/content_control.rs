use crate::source::SourceSpan;

use super::{Diagnostic, DiagnosticCode};

impl Diagnostic {
    pub(crate) fn invalid_content_control_kind(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidContentControlKind,
            message: format!(
                "content control kind must be `rich_text`, `plain_text`, `combo_box`, `drop_down_list`, `date`, `picture`, `checkbox`, `group`, `building_block`, `equation`, `citation`, `bibliography`, `repeating_section`, or `repeating_section_item`, found `{found}`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_content_control_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateContentControlProperty,
            message: format!("content control property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_content_control_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidContentControlProperty,
            message: format!("content control property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_content_control_property(
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedContentControlProperty,
            message: format!(
                "content control property `{name}` is not supported by the selected kind"
            ),
            primary_span,
            file: None,
        }
    }
    pub(crate) fn content_control_kind_in_unsupported_scope(
        kind: &str,
        scope: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidContentControlProperty,
            message: format!(
                "content control kind `{kind}` can wrap only document blocks or whole table rows, not {scope}"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_content_control_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingContentControlArgument,
            message: format!("content control requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_content_control_id(id: u32, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateContentControlId,
            message: format!("content control id `{id}` may be assigned only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_data_store(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownDataStore,
            message: format!(
                "unknown data store `{name}`; declare it with `data_store` before the document"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_data_store_binding(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingDataStoreBinding,
            message: "content control `store` and `xpath` must be provided together".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_data_store_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingDataStoreArgument,
            message: format!("data store requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_data_store_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateDataStoreArgument,
            message: format!("data store argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_data_store_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidDataStoreArgument,
            message: format!("data store argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_data_store_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedDataStoreArgument,
            message: format!("data store argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_data_store(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateDataStore,
            message: format!("data store `{name}` may be declared only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_data_store_item_id(item_id: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateDataStoreItemId,
            message: format!("data store item id `{item_id}` may be declared only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_custom_xml(reason: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidCustomXml,
            message: format!("custom XML must be a well-formed XML document: {reason}"),
            primary_span,
            file: None,
        }
    }
}
