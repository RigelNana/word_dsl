use indexmap::IndexMap;

use crate::core::{Document, SurfaceDesugar};
use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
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

use eval::{EvalEnvironment, ExpressionEngine};
use expand::ExpansionPlanner;
use input::MAX_COLLECTION_ITEMS;
use match_plan::MatchPlanCatalog;
use type_catalog::{EnumKey, TypeCatalog};

#[derive(Clone, Debug, Eq, PartialEq)]
enum InputType {
    String,
    Bool,
    Int,
    Decimal,
    Enum(EnumKey),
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
    graph: &'a ModuleGraph,
    inputs: &'a InputValues,
    synthesize_missing_inputs: bool,
}

impl<'a> Frontend<'a> {
    pub(crate) const fn new(graph: &'a ModuleGraph, inputs: &'a InputValues) -> Self {
        Self {
            graph,
            inputs,
            synthesize_missing_inputs: false,
        }
    }

    pub(crate) const fn for_editor(graph: &'a ModuleGraph, inputs: &'a InputValues) -> Self {
        Self {
            graph,
            inputs,
            synthesize_missing_inputs: true,
        }
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let evaluation = self.evaluate()?;
        let Some(document) = self.graph.root().parse().document() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parser succeeded without a document node",
                SourceSpan::empty(0),
            )]);
        };
        SurfaceDesugar::with_modules(self.graph, document, evaluation).lower()
    }

    fn sort_diagnostics(diagnostics: &mut [Diagnostic]) {
        diagnostics.sort_by_key(|diagnostic| {
            (
                diagnostic.primary_span().file_id(),
                diagnostic.primary_span().start(),
                diagnostic.code().as_str(),
            )
        });
    }

    fn evaluate(&self) -> Result<Evaluation, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let root_parse = self.graph.root().parse();
        let root_scope = [ModuleId::ROOT];
        let type_catalog = TypeCatalog::build_graph(self.graph, &mut diagnostics);

        let declarations: Vec<_> = root_parse.params().collect();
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
                let Some(kind) = type_catalog.resolve_type(
                    &root_scope,
                    self.graph,
                    &type_syntax,
                    &name,
                    &mut diagnostics,
                ) else {
                    continue;
                };
                let default = property.default_value().map(|expression| {
                    if ExpressionEngine::expression_has_name_reference(
                        &expression,
                        &root_scope,
                        self.graph,
                        &type_catalog,
                    ) {
                        Err(Diagnostic::runtime_default_reference(expression.origin()))
                    } else {
                        let empty_params = IndexMap::new();
                        let empty_bindings = IndexMap::new();
                        let environment = EvalEnvironment {
                            params: &empty_params,
                            bindings: &empty_bindings,
                            locals: &[],
                            callables: None,
                            scope: &root_scope,
                            graph: self.graph,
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
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }
        let parameter_types = specs
            .iter()
            .map(|(name, spec)| (name.clone(), spec.kind.clone()))
            .collect();
        let callables =
            callable::CallableCatalog::build_graph(self.graph, &type_catalog, &mut diagnostics);
        if !diagnostics.is_empty() {
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }

        let mut expression_engine = ExpressionEngine::new(type_catalog.clone());
        let mut module_binding_types = IndexMap::<(ModuleId, String), InputType>::new();
        for &module_id in self.graph.evaluation_order() {
            let parse = self.graph.module(module_id).parse();
            let scope = self.graph.static_scope(module_id);
            let file_id = module_id.raw();
            let mut local_types = IndexMap::<String, InputType>::new();
            for &parent_id in scope.iter().skip(1).rev() {
                for ((owner, name), kind) in &module_binding_types {
                    if *owner == parent_id {
                        local_types.insert(name.clone(), kind.clone());
                    }
                }
            }
            let before = diagnostics.len();
            for declaration in parse.lets() {
                let Some(name_token) = declaration.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed binding has no name",
                        declaration.origin().with_file_id(file_id),
                    ));
                    continue;
                };
                let name = name_token.text().to_owned();
                if module_binding_types.contains_key(&(module_id, name.clone())) {
                    diagnostics.push(Diagnostic::duplicate_binding(
                        &name,
                        SourceSpan::from_range(name_token.text_range()).with_file_id(file_id),
                    ));
                    continue;
                }
                let Some(expression) = declaration.value() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed binding has no expression",
                        declaration.origin().with_file_id(file_id),
                    ));
                    continue;
                };
                if let Some(kind) = expression_engine.prepare(
                    &expression,
                    &scope,
                    self.graph,
                    &parameter_types,
                    &local_types,
                    Some(&callables),
                    &mut diagnostics,
                ) {
                    local_types.insert(name.clone(), kind.clone());
                    module_binding_types.insert((module_id, name.clone()), kind.clone());
                    expression_engine.insert_module_binding_type(module_id, name, kind);
                }
            }
            ModuleGraph::stamp_diagnostics(&mut diagnostics, before, module_id);
        }
        if !diagnostics.is_empty() {
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }
        expression_engine.set_module_binding_types(module_binding_types.clone());

        callables.validate_graph(
            self.graph,
            &parameter_types,
            &module_binding_types,
            &mut diagnostics,
        );
        if !diagnostics.is_empty() {
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }

        let match_plans = MatchPlanCatalog::build_graph(
            self.graph,
            &parameter_types,
            &module_binding_types,
            &type_catalog,
            &callables,
            &mut expression_engine,
            &mut diagnostics,
        );
        if !diagnostics.is_empty() {
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }

        let mut bindings = IndexMap::<(ModuleId, String), InputValue>::new();
        for &module_id in self.graph.evaluation_order() {
            let parse = self.graph.module(module_id).parse();
            let scope = self.graph.static_scope(module_id);
            let before = diagnostics.len();
            for declaration in parse.lets() {
                let (Some(name_token), Some(expression)) =
                    (declaration.name(), declaration.value())
                else {
                    continue;
                };
                let environment = EvalEnvironment {
                    params: &parameter_values,
                    bindings: &bindings,
                    locals: &[],
                    callables: Some(&callables),
                    scope: &scope,
                    graph: self.graph,
                };
                match expression_engine.evaluate(&expression, &environment) {
                    Ok(value) => {
                        bindings.insert((module_id, name_token.text().to_owned()), value);
                    }
                    Err(error) => diagnostics.push(error),
                }
            }
            ModuleGraph::stamp_diagnostics(&mut diagnostics, before, module_id);
        }
        if !diagnostics.is_empty() {
            Self::sort_diagnostics(&mut diagnostics);
            return Err(diagnostics);
        }

        let mut planner = ExpansionPlanner::new(
            self.graph,
            &parameter_values,
            &bindings,
            &callables,
            expression_engine,
            match_plans,
        );
        let mut locals = Vec::new();
        planner.visit_node(
            root_parse.syntax().clone(),
            Evaluation::root_instance(),
            &mut locals,
            &mut diagnostics,
        );
        let evaluation = planner.into_evaluation();

        if diagnostics.is_empty() {
            Ok(evaluation)
        } else {
            Self::sort_diagnostics(&mut diagnostics);
            Err(diagnostics)
        }
    }
}
