use indexmap::{IndexMap, IndexSet};

use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
use crate::source::SourceSpan;
use crate::syntax;

use super::input::EnumValue;
use super::{InputType, InputValue};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct EnumKey {
    pub(super) module: ModuleId,
    pub(super) name: String,
}

impl EnumKey {
    pub(super) fn new(module: ModuleId, name: impl Into<String>) -> Self {
        Self {
            module,
            name: name.into(),
        }
    }

    pub(super) fn display_name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct EnumType {
    name: String,
    variants: IndexSet<String>,
}

impl EnumType {
    pub(super) fn contains(&self, variant: &str) -> bool {
        self.variants.contains(variant)
    }

    pub(super) fn variants(&self) -> impl Iterator<Item = &str> {
        self.variants.iter().map(String::as_str)
    }
}

/// Nominal type seam shared by schema validation, expression typing, and match planning.
#[derive(Clone, Debug, Default)]
pub(super) struct TypeCatalog {
    enums: IndexMap<EnumKey, EnumType>,
}

impl TypeCatalog {
    pub(super) fn build_graph(graph: &ModuleGraph, diagnostics: &mut Vec<Diagnostic>) -> Self {
        let mut catalog = Self::default();
        for &module_id in graph.evaluation_order() {
            let parse = graph.module(module_id).parse();
            for declaration in parse.enums() {
                let Some(name_token) = declaration.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed enum declaration has no name",
                        declaration.origin().with_file_id(module_id.raw()),
                    ));
                    continue;
                };
                let name = name_token.text().to_owned();
                let key = EnumKey::new(module_id, name.clone());
                if catalog.enums.contains_key(&key) {
                    diagnostics.push(Diagnostic::duplicate_enum(
                        &name,
                        SourceSpan::from_range(name_token.text_range())
                            .with_file_id(module_id.raw()),
                    ));
                    continue;
                }

                let mut variants = IndexSet::new();
                for variant in declaration.variants() {
                    let variant_name = variant.text().to_owned();
                    if !variants.insert(variant_name.clone()) {
                        diagnostics.push(Diagnostic::duplicate_enum_variant(
                            &name,
                            &variant_name,
                            SourceSpan::from_range(variant.text_range())
                                .with_file_id(module_id.raw()),
                        ));
                    }
                }
                catalog.enums.insert(key, EnumType { name, variants });
            }
        }
        catalog
    }

    pub(super) fn enum_type(&self, key: &EnumKey) -> Option<&EnumType> {
        self.enums.get(key)
    }

    pub(super) fn resolve_local_enum(
        &self,
        scope: &[ModuleId],
        name: &str,
    ) -> Option<(EnumKey, &EnumType)> {
        for &module_id in scope {
            let key = EnumKey::new(module_id, name);
            if let Some(enum_type) = self.enums.get(&key) {
                return Some((key, enum_type));
            }
        }
        None
    }

    pub(super) fn resolve_qualified_enum(
        &self,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        alias: &str,
        name: &str,
    ) -> Option<(EnumKey, &EnumType)> {
        let target_module = graph.resolve_alias_in_scope(scope, alias)?;
        let key = EnumKey::new(target_module, name);
        let enum_type = self.enums.get(&key)?;
        Some((key, enum_type))
    }

    pub(super) fn placeholder_value(&self, kind: &InputType) -> Option<InputValue> {
        match kind {
            InputType::String => Some(InputValue::String("placeholder".to_owned())),
            InputType::Bool => Some(InputValue::Bool(true)),
            InputType::Int => Some(InputValue::Int(1)),
            InputType::Decimal => Some(InputValue::Decimal(
                super::DecimalValue::new(1, 0).expect("1 is a valid decimal"),
            )),
            InputType::Enum(key) => self
                .enum_type(key)
                .and_then(|enum_type| enum_type.variants().next())
                .map(|variant| InputValue::Enum(EnumValue::new(key, variant.to_owned()))),
            InputType::Option(_) => Some(InputValue::Option(None)),
            InputType::List(_) => Some(InputValue::List(Vec::new())),
            InputType::Record(fields) => {
                let mut entries = Vec::with_capacity(fields.len());
                for (name, field_type) in fields {
                    entries.push((name.clone(), self.placeholder_value(field_type)?));
                }
                Some(InputValue::Record(entries))
            }
            InputType::Unknown => None,
        }
    }

    pub(super) fn resolve_type(
        &self,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        syntax: &syntax::ParamType,
        parameter: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InputType> {
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        if syntax.is_record() {
            let mut fields = IndexMap::new();
            for (name, field_type) in syntax.fields() {
                let name_text = name.text().to_owned();
                let Some(field_type) =
                    self.resolve_type(scope, graph, &field_type, parameter, diagnostics)
                else {
                    continue;
                };
                if fields.insert(name_text.clone(), field_type).is_some() {
                    diagnostics.push(Diagnostic::invalid_parameter(
                        parameter,
                        &format!("a record type with unique field `{name_text}`"),
                        SourceSpan::from_range(name.text_range()).with_file_id(file_id),
                    ));
                }
            }
            return Some(InputType::Record(fields));
        }

        if let Some(parts) = syntax.qualified_name() {
            let origin = syntax.origin().with_file_id(file_id);
            if parts.len() == 2 {
                let alias = parts[0].text();
                let enum_name = parts[1].text();
                let Some(target_mod) = graph.resolve_alias_in_scope(scope, alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(
                        alias,
                        SourceSpan::from_range(parts[0].text_range()).with_file_id(file_id),
                    ));
                    return None;
                };
                let key = EnumKey::new(target_mod, enum_name);
                if self.enums.contains_key(&key) {
                    return Some(InputType::Enum(key));
                }
                diagnostics.push(Diagnostic::unknown_type(
                    &format!("{alias}.{enum_name}"),
                    origin,
                ));
                return None;
            }
            let joined: Vec<&str> = parts.iter().map(|t| t.text()).collect();
            diagnostics.push(Diagnostic::unknown_type(&joined.join("."), origin));
            return None;
        }

        let name = syntax.name()?;
        match name.text() {
            "string" => Some(InputType::String),
            "bool" => Some(InputType::Bool),
            "int" => Some(InputType::Int),
            "decimal" => Some(InputType::Decimal),
            "list" => syntax
                .item_type()
                .and_then(|item| self.resolve_type(scope, graph, &item, parameter, diagnostics))
                .map(|item| InputType::List(Box::new(item))),
            "option" => {
                let item = syntax.item_type().and_then(|item| {
                    self.resolve_type(scope, graph, &item, parameter, diagnostics)
                })?;
                if matches!(item, InputType::Option(_)) {
                    diagnostics.push(Diagnostic::invalid_parameter(
                        parameter,
                        "a non-nested option<T>",
                        syntax.origin().with_file_id(file_id),
                    ));
                    None
                } else {
                    Some(InputType::Option(Box::new(item)))
                }
            }
            nominal => {
                if let Some((key, _)) = self.resolve_local_enum(scope, nominal) {
                    Some(InputType::Enum(key))
                } else {
                    diagnostics.push(Diagnostic::unknown_type(
                        nominal,
                        SourceSpan::from_range(name.text_range()).with_file_id(file_id),
                    ));
                    None
                }
            }
        }
    }

    pub(super) fn normalize_evaluated_value(
        &self,
        kind: &InputType,
        value: &InputValue,
    ) -> Option<InputValue> {
        match (kind, value) {
            (InputType::String, InputValue::String(_))
            | (InputType::Bool, InputValue::Bool(_))
            | (InputType::Int, InputValue::Int(_))
            | (InputType::Decimal, InputValue::Decimal(_)) => Some(value.clone()),
            (InputType::Enum(expected), InputValue::Enum(found))
                if &found.key() == expected
                    && self
                        .enum_type(expected)
                        .is_some_and(|kind| kind.contains(found.variant())) =>
            {
                Some(value.clone())
            }
            (InputType::Option(_), InputValue::Option(None)) => Some(InputValue::Option(None)),
            (InputType::Option(item_type), InputValue::Option(Some(item))) => self
                .normalize_evaluated_value(item_type, item)
                .map(|item| InputValue::Option(Some(Box::new(item)))),
            (InputType::Option(item_type), value) => self
                .normalize_evaluated_value(item_type, value)
                .map(|item| InputValue::Option(Some(Box::new(item)))),
            (InputType::List(item_type), InputValue::List(items)) => items
                .iter()
                .map(|item| self.normalize_evaluated_value(item_type, item))
                .collect::<Option<Vec<_>>>()
                .map(InputValue::List),
            (InputType::Record(field_types), InputValue::Record(fields)) => {
                let mut supplied = IndexMap::<&str, &InputValue>::new();
                for (name, value) in fields {
                    if !field_types.contains_key(name) || supplied.insert(name, value).is_some() {
                        return None;
                    }
                }
                let mut normalized = Vec::with_capacity(field_types.len());
                for (name, field_type) in field_types {
                    let value = if let Some(value) = supplied.get(name.as_str()) {
                        self.normalize_evaluated_value(field_type, value)?
                    } else if matches!(field_type, InputType::Option(_)) {
                        InputValue::Option(None)
                    } else {
                        return None;
                    };
                    normalized.push((name.clone(), value));
                }
                Some(InputValue::Record(normalized))
            }
            _ => None,
        }
    }

    pub(super) fn normalize_host_value(
        &self,
        kind: &InputType,
        value: &InputValue,
        path: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InputValue> {
        match (kind, value) {
            (InputType::String, InputValue::String(_))
            | (InputType::Bool, InputValue::Bool(_))
            | (InputType::Int, InputValue::Int(_))
            | (InputType::Decimal, InputValue::Decimal(_)) => Some(value.clone()),
            (InputType::Enum(enum_key), InputValue::String(variant)) => {
                let enum_type = self
                    .enum_type(enum_key)
                    .expect("resolved enum type must remain in its catalog");
                if enum_type.contains(variant) {
                    Some(InputValue::Enum(EnumValue::new(enum_key, variant)))
                } else {
                    diagnostics.push(Diagnostic::invalid_enum_value(
                        path,
                        enum_key.display_name(),
                        variant,
                        origin,
                    ));
                    None
                }
            }
            (InputType::Enum(expected), InputValue::Enum(found))
                if &found.key() == expected
                    && self
                        .enum_type(expected)
                        .is_some_and(|kind| kind.contains(found.variant())) =>
            {
                Some(value.clone())
            }
            (InputType::Option(_), InputValue::Option(None)) => Some(InputValue::Option(None)),
            (InputType::Option(item_type), InputValue::Option(Some(item))) => self
                .normalize_host_value(item_type, item, path, origin, diagnostics)
                .map(|item| InputValue::Option(Some(Box::new(item)))),
            (InputType::Option(item_type), value) => self
                .normalize_host_value(item_type, value, path, origin, diagnostics)
                .map(|item| InputValue::Option(Some(Box::new(item)))),
            (InputType::List(item_type), InputValue::List(items)) => {
                let mut validated = Vec::with_capacity(items.len());
                for (index, item) in items.iter().enumerate() {
                    let item_path = format!("{path}[{index}]");
                    let Some(item) =
                        self.normalize_host_value(item_type, item, &item_path, origin, diagnostics)
                    else {
                        continue;
                    };
                    validated.push(item);
                }
                (validated.len() == items.len()).then_some(InputValue::List(validated))
            }
            (InputType::Record(field_types), InputValue::Record(fields)) => {
                let diagnostics_before = diagnostics.len();
                let mut supplied = IndexMap::<&str, &InputValue>::new();
                for (name, field_value) in fields {
                    let field_path = format!("{path}.{name}");
                    if !field_types.contains_key(name) {
                        diagnostics.push(Diagnostic::unknown_input_field(&field_path, origin));
                        continue;
                    }
                    if supplied.insert(name, field_value).is_some() {
                        diagnostics.push(Diagnostic::duplicate_input_field(&field_path, origin));
                    }
                }

                let mut validated = Vec::with_capacity(field_types.len());
                for (name, field_type) in field_types {
                    let field_path = format!("{path}.{name}");
                    let Some(field_value) = supplied.get(name.as_str()) else {
                        if matches!(field_type, InputType::Option(_)) {
                            validated.push((name.clone(), InputValue::Option(None)));
                        } else {
                            diagnostics.push(Diagnostic::missing_input_field(&field_path, origin));
                        }
                        continue;
                    };
                    if let Some(field_value) = self.normalize_host_value(
                        field_type,
                        field_value,
                        &field_path,
                        origin,
                        diagnostics,
                    ) {
                        validated.push((name.clone(), field_value));
                    }
                }
                (diagnostics.len() == diagnostics_before).then_some(InputValue::Record(validated))
            }
            _ => {
                diagnostics.push(Diagnostic::input_type_mismatch(
                    path,
                    &kind.name(),
                    value.kind_name(),
                    origin,
                ));
                None
            }
        }
    }
}

impl InputType {
    pub(super) fn from_value(value: &InputValue) -> Self {
        match value {
            InputValue::String(_) => Self::String,
            InputValue::Bool(_) => Self::Bool,
            InputValue::Int(_) => Self::Int,
            InputValue::Decimal(_) => Self::Decimal,
            InputValue::Enum(value) => Self::Enum(value.key()),
            InputValue::Option(None) => Self::Option(Box::new(Self::Unknown)),
            InputValue::Option(Some(value)) => Self::Option(Box::new(Self::from_value(value))),
            InputValue::List(items) => Self::List(Box::new(
                items.first().map_or(Self::Unknown, Self::from_value),
            )),
            InputValue::Record(fields) => Self::Record(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), Self::from_value(value)))
                    .collect(),
            ),
        }
    }

    pub(super) fn name(&self) -> String {
        match self {
            Self::String => "string".to_owned(),
            Self::Bool => "bool".to_owned(),
            Self::Int => "int".to_owned(),
            Self::Decimal => "decimal".to_owned(),
            Self::Enum(key) => key.display_name().to_owned(),
            Self::Option(item) => format!("option<{}>", item.name()),
            Self::List(item) => format!("list<{}>", item.name()),
            Self::Record(fields) => {
                let mut output = String::from("{ ");
                for (index, (name, field_type)) in fields.iter().enumerate() {
                    if index > 0 {
                        output.push_str(", ");
                    }
                    output.push_str(name);
                    output.push_str(": ");
                    output.push_str(&field_type.name());
                }
                output.push_str(" }");
                output
            }
            Self::Unknown => "_".to_owned(),
        }
    }

    pub(super) fn accepts(&self, value: &InputValue) -> bool {
        match (self, value) {
            (Self::String, InputValue::String(_))
            | (Self::Bool, InputValue::Bool(_))
            | (Self::Int, InputValue::Int(_))
            | (Self::Decimal, InputValue::Decimal(_))
            | (Self::Unknown, _) => true,
            (Self::Enum(expected), InputValue::Enum(found)) => &found.key() == expected,
            (Self::Option(_), InputValue::Option(None)) => true,
            (Self::Option(item_type), InputValue::Option(Some(item))) => item_type.accepts(item),
            (Self::List(item_type), InputValue::List(items)) => {
                items.iter().all(|item| item_type.accepts(item))
            }
            (Self::Record(field_types), InputValue::Record(fields)) => {
                fields.len() == field_types.len()
                    && field_types.iter().all(|(name, field_type)| {
                        fields
                            .iter()
                            .find(|(field_name, _)| field_name == name)
                            .is_some_and(|(_, value)| field_type.accepts(value))
                    })
            }
            _ => false,
        }
    }
}
