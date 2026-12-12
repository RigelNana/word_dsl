use std::fmt;

use crate::source::SourceSpan;

mod bib;
mod bookmark;
mod code;
mod comment;
mod content_control;
mod json;
mod link;
mod module;
mod note;
mod numbering;
mod region;
mod revision;
mod table;
pub use code::DiagnosticCode;
pub use json::{DIAGNOSTIC_JSON_SCHEMA_VERSION, DiagnosticReport};

/// One error with a stable code, optional originating module path, and a primary source span.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    code: DiagnosticCode,
    message: String,
    primary_span: SourceSpan,
    file: Option<String>,
}

impl Diagnostic {
    pub(crate) const fn make(
        code: DiagnosticCode,
        message: String,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code,
            message,
            primary_span,
            file: None,
        }
    }

    /// Returns the relative module path where this diagnostic originated, or `None` for the entry file.
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    pub(crate) fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub(crate) fn set_file_if_missing(&mut self, file: &str) {
        if self.file.is_none() {
            self.file = Some(file.to_owned());
        }
    }

    pub(crate) fn set_file_id_if_root(&mut self, file_id: u32) {
        if file_id != 0 && self.primary_span.file_id() == 0 {
            self.primary_span = self.primary_span.with_file_id(file_id);
        }
    }

    pub(crate) fn with_file_id_if_root(mut self, file_id: u32) -> Self {
        self.set_file_id_if_root(file_id);
        self
    }
    pub(crate) fn expected(expected: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::ExpectedSyntax,
            message: format!("expected {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unexpected(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnexpectedSyntax,
            message: format!("unexpected {found}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn source_too_large() -> Self {
        Self {
            code: DiagnosticCode::SourceTooLarge,
            message: "source exceeds the 4 GiB offset limit".to_owned(),
            primary_span: SourceSpan::empty(0),
            file: None,
        }
    }

    pub(crate) fn invalid_xml_character(character: char, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidXmlCharacter,
            message: format!(
                "character U+{:04X} is not allowed in Word XML text",
                character as u32
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_heading_level(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidHeadingLevel,
            message: format!("heading level must be from 1 through 9, found `{found}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_list_kind(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListKind,
            message: format!("list kind must be `.unordered` or `.ordered`, found `{found}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_list_start(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListStart,
            message: format!(
                "ordered list start must be from 1 through 2147483647, found `{found}`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_unordered_list_start(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidListStart,
            message: format!("unordered list does not accept `start`, found `{found}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_string_escape(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidStringEscape,
            message: format!("invalid string escape `{found}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_params(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateParams,
            "params may be declared only once".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn invalid_parameter(name: &str, expected: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidParameter,
            format!("parameter `{name}` must declare {expected}"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_parameter(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateParameter,
            format!("parameter `{name}` may be declared only once"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_enum(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateEnum,
            format!("enum `{name}` may be declared only once"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_enum_variant(
        enum_name: &str,
        variant: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateEnumVariant,
            format!("enum `{enum_name}` declares variant `{variant}` more than once"),
            primary_span,
        )
    }

    pub(crate) fn unknown_type(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownType,
            format!("unknown type `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_enum_value(
        path: &str,
        enum_name: &str,
        variant: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidEnumValue,
            format!("parameter `{path}` requires a variant of `{enum_name}`, found `{variant}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_match_type(found: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidMatchType,
            format!("match scrutinee must be enum or option, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn unknown_match_variant(
        enum_name: &str,
        variant: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownMatchVariant,
            format!("enum `{enum_name}` has no variant `{variant}`"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_match_pattern(pattern: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateMatchPattern,
            format!("match pattern `{pattern}` is duplicated"),
            primary_span,
        )
    }

    pub(crate) fn non_exhaustive_match(missing: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::NonExhaustiveMatch,
            format!("match is not exhaustive; missing {missing}"),
            primary_span,
        )
    }

    pub(crate) fn unreachable_match_pattern(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnreachableMatchPattern,
            "match arm is unreachable after `_`".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn invalid_match_pattern(
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidMatchPattern,
            format!("match requires {expected}, found `{found}`"),
            primary_span,
        )
    }

    pub(crate) fn missing_input(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::MissingInput,
            format!("required parameter `{name}` was not supplied"),
            primary_span,
        )
    }

    pub(crate) fn unknown_input(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownInput,
            format!("host input `{name}` has no parameter declaration"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_input(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateInput,
            format!("host input `{name}` may be supplied only once"),
            primary_span,
        )
    }

    pub(crate) fn input_type_mismatch(
        name: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::InputTypeMismatch,
            format!("parameter `{name}` requires {expected}, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn default_type_mismatch(
        name: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::DefaultTypeMismatch,
            format!("default for parameter `{name}` requires {expected}, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn runtime_default_reference(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::RuntimeDefaultReference,
            "parameter defaults cannot reference runtime values".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn duplicate_binding(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateBinding,
            format!("binding `{name}` may be declared only once"),
            primary_span,
        )
    }

    pub(crate) fn undefined_name(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UndefinedName,
            format!("undefined expression name `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn unknown_member(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownMember,
            format!("unknown parameter member `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn invalid_expression_type(
        operator: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidExpressionType,
            format!("operator `{operator}` requires {expected}, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn expression_overflow(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::ExpressionOverflow,
            "expression overflows its exact numeric type".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn non_boolean_condition(found: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::NonBooleanCondition,
            format!("if condition must be bool, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn invalid_interpolation_type(found: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidInterpolationType,
            format!("inline interpolation requires string, int, or decimal, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn unsupported_runtime_expression(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnsupportedRuntimeExpression,
            "runtime constructor expressions are currently supported only for boolean content-control properties".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn expression_budget_exceeded(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::ExpressionBudgetExceeded,
            "expression exceeds the deterministic evaluation budget".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn non_iterable_expression(found: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::NonIterableExpression,
            format!("for iterable must be a list, found {found}"),
            primary_span,
        )
    }

    pub(crate) fn collection_budget_exceeded(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::CollectionBudgetExceeded,
            "collection data exceeds the deterministic item budget".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn expansion_budget_exceeded(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::ExpansionBudgetExceeded,
            "block expansion exceeds the deterministic output-node budget".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn missing_input_field(path: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::MissingInputField,
            format!("required parameter field `{path}` was not supplied"),
            primary_span,
        )
    }

    pub(crate) fn unknown_input_field(path: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownInputField,
            format!("host input field `{path}` has no declaration"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_input_field(path: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateInputField,
            format!("host input field `{path}` may be supplied only once"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_callable(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateCallable,
            format!("callable `{name}` may be declared only once"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_callable_parameter(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateCallableParameter,
            format!("callable parameter `{name}` may be declared only once"),
            primary_span,
        )
    }

    pub(crate) fn unknown_callable(name: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownCallable,
            format!("unknown callable `{name}`"),
            primary_span,
        )
    }

    pub(crate) fn missing_callable_argument(
        callable: &str,
        argument: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::MissingCallableArgument,
            format!("callable `{callable}` requires argument `{argument}`"),
            primary_span,
        )
    }

    pub(crate) fn unknown_callable_argument(
        callable: &str,
        argument: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::UnknownCallableArgument,
            format!("callable `{callable}` has no argument `{argument}`"),
            primary_span,
        )
    }

    pub(crate) fn duplicate_callable_argument(
        callable: &str,
        argument: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::DuplicateCallableArgument,
            format!("callable `{callable}` argument `{argument}` may be supplied only once"),
            primary_span,
        )
    }

    pub(crate) fn invalid_callable_argument_order(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidCallableArgumentOrder,
            "positional arguments must precede named arguments".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn callable_argument_type_mismatch(
        callable: &str,
        argument: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::CallableArgumentTypeMismatch,
            format!(
                "callable `{callable}` argument `{argument}` requires {expected}, found {found}"
            ),
            primary_span,
        )
    }

    pub(crate) fn callable_return_type_mismatch(
        callable: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::CallableReturnTypeMismatch,
            format!("function `{callable}` returns {found}, but declares {expected}"),
            primary_span,
        )
    }

    pub(crate) fn callable_kind_mismatch(
        callable: &str,
        expected: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self::new_frontend(
            DiagnosticCode::CallableKindMismatch,
            format!("callable `{callable}` is {found}; {expected} is required here"),
            primary_span,
        )
    }

    pub(crate) fn recursive_callable(cycle: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::RecursiveCallable,
            format!("recursive callable cycle is forbidden: {cycle}"),
            primary_span,
        )
    }

    pub(crate) fn callable_budget_exceeded(primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::CallableBudgetExceeded,
            "callable analysis or execution exceeds the deterministic budget".to_owned(),
            primary_span,
        )
    }

    pub(crate) fn invalid_callable(name: &str, expected: &str, primary_span: SourceSpan) -> Self {
        Self::new_frontend(
            DiagnosticCode::InvalidCallable,
            format!("callable `{name}` requires {expected}"),
            primary_span,
        )
    }

    fn new_frontend(code: DiagnosticCode, message: String, primary_span: SourceSpan) -> Self {
        Self {
            code,
            message,
            primary_span,
            file: None,
        }
    }

    pub(crate) fn internal_invariant(message: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InternalInvariant,
            message: message.to_owned(),
            primary_span,
            file: None,
        }
    }

    /// Returns the stable diagnostic code.
    pub const fn code(&self) -> DiagnosticCode {
        self.code
    }

    /// Returns the human-readable error message.
    pub fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn missing_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingImageArgument,
            message: format!("image requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateImageArgument,
            message: format!("image argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_image_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedImageArgument,
            message: format!("image argument `{name}` is not supported by inline images"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_image_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidImageArgument,
            message: format!("image argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_image_size(
        dimension: &str,
        found: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidImageSize,
            message: format!(
                "image {dimension} must be a positive absolute `pt`, `mm`, `cm`, or `in` length representable in EMU, found `{found}`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn asset_load_failed(source: &str, detail: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::AssetLoadFailed,
            message: format!("failed to load image asset `{source}`: {detail}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_image_format(source: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedImageFormat,
            message: format!("image asset `{source}` must contain PNG or JPEG bytes"),
            primary_span,
            file: None,
        }
    }
    pub(crate) fn missing_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::MissingFieldArgument,
            message: format!("field `{constructor}` requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::DuplicateFieldArgument,
            message: format!("field `{constructor}` argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_field_argument(
        constructor: &str,
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidFieldArgument,
            message: format!("field `{constructor}` argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_field_argument(
        constructor: &str,
        name: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedFieldArgument,
            message: format!("field `{constructor}` does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_field_call(found: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedFieldCall,
            message: format!(
                "unsupported field call `{found}`; expected `@word.page()`, `@word.pages()`, `@word.ref(...)`, or `@word.page_ref(...)`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_metadata(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateMetadata,
            message: "metadata may be declared only once".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_metadata_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateMetadataProperty,
            message: format!("metadata property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_metadata_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidMetadataProperty,
            message: format!("metadata property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_metadata_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedMetadataProperty,
            message: format!("metadata property `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_settings(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSettings,
            message: "settings may be declared only once".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_settings_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSettingsProperty,
            message: format!("settings property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_settings_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidSettingsProperty,
            message: format!("settings property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_settings_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedSettingsProperty,
            message: format!("settings property `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }
    pub(crate) fn duplicate_theme(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTheme,
            message: "theme may be declared only once".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_theme_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateThemeProperty,
            message: format!("theme property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_theme_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidThemeProperty,
            message: format!("theme property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateStyle,
            message: format!("style `{name}` may be declared only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_style_property(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateStyleProperty,
            message: format!("style property `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_style_property(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidStyleProperty,
            message: format!("style property `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_paragraph_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateParagraphArgument,
            message: format!("paragraph argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_paragraph_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidParagraphArgument,
            message: format!("paragraph argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_paragraph_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedParagraphArgument,
            message: format!("paragraph argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownStyle,
            message: format!("unknown paragraph style `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_style_kind(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedStyleKind,
            message: format!(
                "style kind `{name}` is not supported; expected `paragraph`, `character`, or `table`"
            ),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_span_formatting_argument(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingSpanStyleArgument,
            message: "span requires at least one of `style`, `font`, `color`, or a font property"
                .to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_span_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSpanArgument,
            message: format!("span argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_span_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidSpanArgument,
            message: format!("span argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_span_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedSpanArgument,
            message: format!("span does not support argument `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_span(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptySpan,
            message: "span must contain inline content".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_character_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownCharacterStyle,
            message: format!("unknown character style `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unknown_table_style(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnknownTableStyle,
            message: format!("unknown table style `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn wrong_style_kind(
        name: &str,
        found: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::WrongStyleKind,
            message: format!("style `{name}` is a {found} style; a {expected} style is required"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_section_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateSectionArgument,
            message: format!("section argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_section_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidSectionArgument,
            message: format!("section argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_section_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedSectionArgument,
            message: format!("section argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn mixed_section_content(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MixedSectionContent,
            message: "document blocks cannot be mixed with explicit sections".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_textbox_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingTextboxArgument,
            message: format!("textbox requires `{name}`"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_textbox_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateTextboxArgument,
            message: format!("textbox argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_textbox_argument(
        constructor: &str,
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidTextboxArgument,
            message: format!("{constructor} argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_textbox_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedTextboxArgument,
            message: format!("textbox argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn empty_textbox_body(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::EmptyTextboxBody,
            message: "textbox requires at least one block in its body".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn nested_textbox(primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::NestedTextbox,
            message: "a textbox cannot be nested inside another textbox".to_owned(),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_math_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingMathArgument,
            message: format!("math requires {name}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_math_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateMathArgument,
            message: format!("math argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_math_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidMathArgument,
            message: format!("math argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_math_expression(message: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::InvalidMathExpression,
            message: format!("invalid math expression: {message}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_math_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedMathArgument,
            message: format!("math argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn missing_code_argument(expected: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::MissingCodeArgument,
            message: format!("`@code` requires {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn duplicate_code_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::DuplicateCodeArgument,
            message: format!("`@code` argument `{name}` may appear only once"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn invalid_code_argument(
        name: &str,
        expected: &str,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            code: DiagnosticCode::InvalidCodeArgument,
            message: format!("`@code` argument `{name}` must be {expected}"),
            primary_span,
            file: None,
        }
    }

    pub(crate) fn unsupported_code_argument(name: &str, primary_span: SourceSpan) -> Self {
        Self {
            code: DiagnosticCode::UnsupportedCodeArgument,
            message: format!("`@code` argument `{name}` is not supported"),
            primary_span,
            file: None,
        }
    }

    /// Returns the primary source range.
    pub const fn primary_span(&self) -> SourceSpan {
        self.primary_span
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}
