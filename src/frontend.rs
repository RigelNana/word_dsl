use indexmap::IndexMap;

use crate::core::{Document, SurfaceDesugar};
use crate::diagnostic::Diagnostic;
use crate::source::SourceSpan;
use crate::syntax;

mod callable;
mod eval;
mod expand;
mod expression;
mod input;
mod match_plan;
mod type_catalog;

pub(crate) use expand::{
    Evaluation, ExpandedBlock, ExpandedInline, ExpandedListEntry, ExpandedTableItem,
    ExpandedTableRowItem, ExpansionId,
};
pub use input::{DecimalParseError, DecimalValue, InputJsonError, InputValue, InputValues};

use eval::{EvalEnvironment, ExpressionEngine, expression_has_name_reference};
use expand::ExpansionPlanner;
use input::MAX_COLLECTION_ITEMS;
use match_plan::MatchPlanCatalog;
use type_catalog::TypeCatalog;

#[derive(Clone, Debug, Eq, PartialEq)]
enum InputType {
    String,
    Bool,
    Int,
    Decimal,
    Enum(String),
    Option(Box<InputType>),
    List(Box<InputType>),
    Record(IndexMap<String, InputType>),
    Unknown,
}

struct ParamSpec {
    name: String,
    kind: InputType,
    default: Option<Result<InputValue, Diagnostic>>,
    origin: SourceSpan,
}

/// Pure front-end seam: host validation, binding, typing, evaluation, expansion plan, then Core.
pub(crate) struct Frontend<'a> {
    parse: &'a syntax::Parse,
    inputs: &'a InputValues,
    synthesize_missing_inputs: bool,
}

impl<'a> Frontend<'a> {
    pub(crate) const fn new(parse: &'a syntax::Parse, inputs: &'a InputValues) -> Self {
        Self {
            parse,
            inputs,
            synthesize_missing_inputs: false,
        }
    }

    pub(crate) const fn for_editor(parse: &'a syntax::Parse, inputs: &'a InputValues) -> Self {
        Self {
            parse,
            inputs,
            synthesize_missing_inputs: true,
        }
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let evaluation = self.evaluate()?;
        let Some(document) = self.parse.document() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parser succeeded without a document node",
                SourceSpan::empty(0),
            )]);
        };
        SurfaceDesugar::with_evaluation(
            document,
            self.parse.metadata().collect(),
            self.parse.settings().collect(),
            self.parse.themes().collect(),
            self.parse.styles().collect(),
            self.parse.data_stores().collect(),
            self.parse.numberings().collect(),
            evaluation,
        )
        .lower()
    }

    fn evaluate(&self) -> Result<Evaluation, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let type_catalog = TypeCatalog::build(self.parse, &mut diagnostics);
        let declarations: Vec<_> = self.parse.params().collect();
        if declarations.len() > 1 {
            diagnostics.extend(
                declarations
                    .iter()
                    .skip(1)
                    .map(|declaration| Diagnostic::duplicate_params(declaration.origin())),
            );
        }
        let declaration_origin = declarations
            .first()
            .map_or(SourceSpan::empty(0), syntax::Params::origin);
        let mut specs = IndexMap::<String, ParamSpec>::new();
        let mut default_engine = ExpressionEngine::new(type_catalog.clone());
        if let Some(declaration) = declarations.first() {
            for property in declaration.properties() {
                let Some(name_token) = property.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed parameter has no name",
                        property.origin(),
                    ));
                    continue;
                };
                let name = name_token.text().to_owned();
                let name_origin = SourceSpan::from_range(name_token.text_range());
                if specs.contains_key(&name) {
                    diagnostics.push(Diagnostic::duplicate_parameter(&name, name_origin));
                    continue;
                }
                let Some(type_syntax) = property.param_type() else {
                    diagnostics.push(Diagnostic::invalid_parameter(
                        &name,
                        "a type expression",
                        property.origin(),
                    ));
                    continue;
                };
                let Some(kind) = type_catalog.resolve_type(&type_syntax, &name, &mut diagnostics)
                else {
                    continue;
                };
                let default = property.default_value().map(|expression| {
                    if expression_has_name_reference(&expression, &type_catalog) {
                        Err(Diagnostic::runtime_default_reference(expression.origin()))
                    } else {
                        let empty = IndexMap::new();
                        let environment = EvalEnvironment {
                            params: &empty,
                            bindings: &empty,
                            locals: &[],
                            callables: None,
                        };
                        default_engine.evaluate_with_expected(
                            &expression,
                            &environment,
                            Some(&kind),
                        )
                    }
                });
                specs.insert(
                    name.clone(),
                    ParamSpec {
                        name,
                        kind,
                        default,
                        origin: property.origin(),
                    },
                );
            }
        }

        let mut parameter_values = IndexMap::<String, InputValue>::new();
        let mut supplied = IndexMap::<String, ()>::new();
        for (name, value) in self.inputs.entries() {
            if supplied.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_input(name, declaration_origin));
                continue;
            }
            let Some(spec) = specs.get(name) else {
                diagnostics.push(Diagnostic::unknown_input(name, declaration_origin));
                continue;
            };
            if value
                .collection_item_count()
                .is_none_or(|count| count > MAX_COLLECTION_ITEMS)
            {
                diagnostics.push(Diagnostic::collection_budget_exceeded(spec.origin));
                continue;
            }
            if let Some(value) = type_catalog.normalize_host_value(
                &spec.kind,
                value,
                name,
                spec.origin,
                &mut diagnostics,
            ) {
                parameter_values.insert(name.to_owned(), value);
            }
        }

        for spec in specs.values() {
            let normalized_default = match &spec.default {
                Some(Ok(default)) => Some((
                    default,
                    type_catalog.normalize_evaluated_value(&spec.kind, default),
                )),
                _ => None,
            };
            if parameter_values.contains_key(&spec.name) || supplied.contains_key(&spec.name) {
                if let Some(Err(error)) = &spec.default {
                    diagnostics.push(error.clone());
                } else if let Some((default, None)) = normalized_default {
                    diagnostics.push(Diagnostic::default_type_mismatch(
                        &spec.name,
                        &spec.kind.name(),
                        default.kind_name(),
                        spec.origin,
                    ));
                }
                continue;
            }
            match (&spec.default, normalized_default) {
                (Some(Ok(_)), Some((_, Some(default)))) => {
                    parameter_values.insert(spec.name.clone(), default);
                }
                (Some(Ok(default)), Some((_, None))) => {
                    diagnostics.push(Diagnostic::default_type_mismatch(
                        &spec.name,
                        &spec.kind.name(),
                        default.kind_name(),
                        spec.origin,
                    ));
                }
                (Some(Err(error)), _) => diagnostics.push(error.clone()),
                (None, _) if matches!(spec.kind, InputType::Option(_)) => {
                    parameter_values.insert(spec.name.clone(), InputValue::Option(None));
                }
                (None, _) if self.synthesize_missing_inputs => {
                    if let Some(placeholder) = type_catalog.placeholder_value(&spec.kind) {
                        parameter_values.insert(spec.name.clone(), placeholder);
                    } else {
                        diagnostics.push(Diagnostic::missing_input(&spec.name, spec.origin));
                    }
                }
                (None, _) => diagnostics.push(Diagnostic::missing_input(&spec.name, spec.origin)),
                (Some(Ok(_)), None) => unreachable!("successful defaults are normalized above"),
            }
        }

        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }
        let parameter_types = specs
            .iter()
            .map(|(name, spec)| (name.clone(), spec.kind.clone()))
            .collect();
        let callables =
            callable::CallableCatalog::build(self.parse, &type_catalog, &mut diagnostics);
        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }

        let mut expression_engine = ExpressionEngine::new(type_catalog.clone());
        let mut binding_types = IndexMap::<String, InputType>::new();
        for declaration in self.parse.lets() {
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed binding has no name",
                    declaration.origin(),
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            if binding_types.contains_key(&name) {
                diagnostics.push(Diagnostic::duplicate_binding(
                    &name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            let Some(expression) = declaration.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed binding has no expression",
                    declaration.origin(),
                ));
                continue;
            };
            if let Some(kind) = expression_engine.prepare(
                &expression,
                &parameter_types,
                &binding_types,
                Some(&callables),
                &mut diagnostics,
            ) {
                binding_types.insert(name, kind);
            }
        }
        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }

        callables.validate(
            self.parse,
            &parameter_types,
            &binding_types,
            &mut diagnostics,
        );
        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }

        let match_plans = MatchPlanCatalog::build(
            self.parse,
            &parameter_types,
            &binding_types,
            &type_catalog,
            &callables,
            &mut expression_engine,
            &mut diagnostics,
        );
        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }

        let mut bindings = IndexMap::<String, InputValue>::new();
        for declaration in self.parse.lets() {
            let (Some(name_token), Some(expression)) = (declaration.name(), declaration.value())
            else {
                continue;
            };
            let environment = EvalEnvironment {
                params: &parameter_values,
                bindings: &bindings,
                locals: &[],
                callables: Some(&callables),
            };
            match expression_engine.evaluate(&expression, &environment) {
                Ok(value) => {
                    bindings.insert(name_token.text().to_owned(), value);
                }
                Err(error) => diagnostics.push(error),
            }
        }
        if !diagnostics.is_empty() {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            return Err(diagnostics);
        }

        let mut planner = ExpansionPlanner::new(
            &parameter_values,
            &bindings,
            &callables,
            expression_engine,
            match_plans,
        );
        let mut locals = Vec::new();
        planner.visit_node(
            self.parse.syntax().clone(),
            Evaluation::root_instance(),
            &mut locals,
            &mut diagnostics,
        );
        let evaluation = planner.into_evaluation();

        if diagnostics.is_empty() {
            Ok(evaluation)
        } else {
            diagnostics.sort_by_key(|diagnostic| {
                (
                    diagnostic.primary_span().start(),
                    diagnostic.code().as_str(),
                )
            });
            Err(diagnostics)
        }
    }
}
