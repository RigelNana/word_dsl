use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::source::SourceSpan;
use crate::syntax::{self, SyntaxKind};

use super::InputType;
use super::expression::{lower_expression, type_compatible};
use super::type_catalog::TypeCatalog;

pub(super) const MAX_CALLABLES: usize = 1_024;
pub(super) const MAX_CALLABLE_PARAMETERS: usize = 64;
const MAX_CALL_GRAPH_EDGES: usize = 10_000;

#[derive(Clone)]
pub(super) struct CallableParameter {
    pub(super) name: String,
    pub(super) kind: InputType,
    pub(super) default: Option<syntax::Expression>,
    pub(super) origin: SourceSpan,
}

#[derive(Clone)]
pub(super) struct FunctionSpec {
    pub(super) name: String,
    pub(super) parameters: Vec<CallableParameter>,
    pub(super) return_type: InputType,
    pub(super) body: syntax::Expression,
    pub(super) origin: SourceSpan,
}

#[derive(Clone)]
pub(super) struct ComponentSpec {
    pub(super) name: String,
    pub(super) parameters: Vec<CallableParameter>,
    pub(super) kind: syntax::ComponentKind,
    declaration: syntax::ComponentDeclaration,
    pub(super) origin: SourceSpan,
}

impl ComponentSpec {
    pub(super) fn blocks(&self) -> impl Iterator<Item = syntax::Block> + '_ {
        self.declaration.blocks()
    }

    pub(super) fn inline_body(&self) -> Option<syntax::InlineSequence> {
        self.declaration.inline_body()
    }
}

#[derive(Clone, Copy)]
pub(super) enum CallableSpecRef<'a> {
    Function(&'a FunctionSpec),
    Component(&'a ComponentSpec),
}

impl<'a> CallableSpecRef<'a> {
    pub(super) fn parameters(self) -> &'a [CallableParameter] {
        match self {
            Self::Function(spec) => &spec.parameters,
            Self::Component(spec) => &spec.parameters,
        }
    }

    pub(super) fn kind_name(self) -> &'static str {
        match self {
            Self::Function(_) => "a data function",
            Self::Component(spec) => match spec.kind {
                syntax::ComponentKind::Blocks => "a blocks component",
                syntax::ComponentKind::Inline => "an inline component",
            },
        }
    }
}

pub(super) struct CallableCatalog {
    functions: IndexMap<String, FunctionSpec>,
    components: IndexMap<String, ComponentSpec>,
    types: TypeCatalog,
}

impl CallableCatalog {
    pub(super) fn build(
        parse: &syntax::Parse,
        types: &TypeCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut catalog = Self {
            functions: IndexMap::new(),
            components: IndexMap::new(),
            types: types.clone(),
        };

        let mut declaration_count = 0_usize;
        for declaration in parse.functions() {
            declaration_count += 1;
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed function declaration has no name",
                    declaration.origin(),
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_origin = SourceSpan::from_range(name_token.text_range());
            if catalog.contains(&name) {
                diagnostics.push(Diagnostic::duplicate_callable(&name, name_origin));
                continue;
            }
            let parameters = parse_parameters(&name, declaration.parameters(), types, diagnostics);
            let Some(return_syntax) = declaration.return_type() else {
                diagnostics.push(Diagnostic::invalid_callable(
                    &name,
                    "a data return type",
                    declaration.origin(),
                ));
                continue;
            };
            let Some(return_type) = types.resolve_type(&return_syntax, &name, diagnostics) else {
                continue;
            };
            let Some(body) = declaration.body() else {
                diagnostics.push(Diagnostic::invalid_callable(
                    &name,
                    "one pure expression body",
                    declaration.origin(),
                ));
                continue;
            };
            catalog.functions.insert(
                name.clone(),
                FunctionSpec {
                    name,
                    parameters,
                    return_type,
                    body,
                    origin: declaration.origin(),
                },
            );
        }

        for declaration in parse.components() {
            declaration_count += 1;
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed component declaration has no name",
                    declaration.origin(),
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_origin = SourceSpan::from_range(name_token.text_range());
            if catalog.contains(&name) {
                diagnostics.push(Diagnostic::duplicate_callable(&name, name_origin));
                continue;
            }
            let parameters = parse_parameters(&name, declaration.parameters(), types, diagnostics);
            let Some(kind) = declaration.kind() else {
                diagnostics.push(Diagnostic::invalid_callable(
                    &name,
                    "a `blocks` or `inline` result kind",
                    declaration.origin(),
                ));
                continue;
            };
            catalog.components.insert(
                name.clone(),
                ComponentSpec {
                    name,
                    parameters,
                    kind,
                    declaration: declaration.clone(),
                    origin: declaration.origin(),
                },
            );
        }

        if declaration_count > MAX_CALLABLES {
            diagnostics.push(Diagnostic::callable_budget_exceeded(SourceSpan::empty(0)));
        }
        catalog
    }

    pub(super) fn validate(
        &self,
        parse: &syntax::Parse,
        parameters: &IndexMap<String, InputType>,
        bindings: &IndexMap<String, InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        self.validate_calls_and_graph(parse, parameters, bindings, diagnostics);
        self.validate_function_types(parameters, bindings, diagnostics);
    }

    pub(super) fn function(&self, name: &str) -> Option<&FunctionSpec> {
        self.functions.get(name)
    }

    pub(super) fn component(&self, name: &str) -> Option<&ComponentSpec> {
        self.components.get(name)
    }

    pub(super) fn get(&self, name: &str) -> Option<CallableSpecRef<'_>> {
        self.function(name)
            .map(CallableSpecRef::Function)
            .or_else(|| self.component(name).map(CallableSpecRef::Component))
    }

    fn contains(&self, name: &str) -> bool {
        self.functions.contains_key(name) || self.components.contains_key(name)
    }

    fn validate_calls_and_graph(
        &self,
        parse: &syntax::Parse,
        parameters: &IndexMap<String, InputType>,
        bindings: &IndexMap<String, InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut edges = IndexMap::<String, Vec<String>>::new();
        for name in self.functions.keys().chain(self.components.keys()) {
            edges.insert(name.clone(), Vec::new());
        }
        let mut edge_count = 0_usize;

        for node in parse.syntax().descendants() {
            let Some(call) = syntax::CallExpression::cast(node.clone()) else {
                continue;
            };
            let Some(callee) = call.callee() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed call expression has no callee",
                    call.origin(),
                ));
                continue;
            };
            let name = callee.text();
            let Some(spec) = self.get(name) else {
                diagnostics.push(Diagnostic::unknown_callable(
                    name,
                    SourceSpan::from_range(callee.text_range()),
                ));
                continue;
            };
            let arguments = validate_argument_shape(name, spec.parameters(), &call, diagnostics);
            validate_call_context(spec, &node, call.origin(), diagnostics);

            let owner = callable_owner(&node);
            if owner
                .as_ref()
                .is_none_or(|owner| !self.functions.contains_key(owner))
            {
                let mut values = bindings.clone();
                if let Some(component) = owner.as_ref().and_then(|owner| self.component(owner)) {
                    values.extend(
                        component
                            .parameters
                            .iter()
                            .map(|parameter| (parameter.name.clone(), parameter.kind.clone())),
                    );
                }
                add_lexical_loop_types(
                    &node,
                    call.origin(),
                    parameters,
                    &mut values,
                    self,
                    diagnostics,
                );
                validate_argument_types(
                    name,
                    spec.parameters(),
                    &arguments,
                    parameters,
                    &values,
                    self,
                    diagnostics,
                );
            }

            if let Some(owner) = owner {
                let entry = edges
                    .get_mut(&owner)
                    .expect("every callable owner is catalogued before graph construction");
                if !entry.iter().any(|called| called == name) {
                    entry.push(name.to_owned());
                    edge_count += 1;
                }
            }
        }

        if edge_count > MAX_CALL_GRAPH_EDGES {
            diagnostics.push(Diagnostic::callable_budget_exceeded(SourceSpan::empty(0)));
            return;
        }
        validate_acyclic(&edges, self, diagnostics);
    }

    fn validate_function_types(
        &self,
        parameters: &IndexMap<String, InputType>,
        bindings: &IndexMap<String, InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for function in self.functions.values() {
            self.validate_parameter_defaults(&function.name, &function.parameters, diagnostics);
            let mut values = bindings.clone();
            values.extend(
                function
                    .parameters
                    .iter()
                    .map(|parameter| (parameter.name.clone(), parameter.kind.clone())),
            );
            if let Some(found) = infer_expression_type(
                &function.body,
                parameters,
                &values,
                self,
                Some(&function.return_type),
                diagnostics,
            ) && !type_compatible(&function.return_type, &found)
            {
                diagnostics.push(Diagnostic::callable_return_type_mismatch(
                    &function.name,
                    &function.return_type.name(),
                    &found.name(),
                    function.body.origin(),
                ));
            }
        }
        for component in self.components.values() {
            self.validate_parameter_defaults(&component.name, &component.parameters, diagnostics);
        }
    }

    fn validate_parameter_defaults(
        &self,
        callable: &str,
        parameters: &[CallableParameter],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut earlier = IndexMap::new();
        let empty_parameters = IndexMap::new();
        for parameter in parameters {
            if let Some(default) = &parameter.default
                && let Some(found) = infer_expression_type(
                    default,
                    &empty_parameters,
                    &earlier,
                    self,
                    Some(&parameter.kind),
                    diagnostics,
                )
                && !type_compatible(&parameter.kind, &found)
            {
                diagnostics.push(Diagnostic::callable_argument_type_mismatch(
                    callable,
                    &parameter.name,
                    &parameter.kind.name(),
                    &found.name(),
                    default.origin(),
                ));
            }
            earlier.insert(parameter.name.clone(), parameter.kind.clone());
        }
    }
}

fn parse_parameters(
    callable: &str,
    parameters: impl IntoIterator<Item = syntax::CallableParameter>,
    types: &TypeCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<CallableParameter> {
    let mut parsed = Vec::new();
    let mut names = IndexMap::<String, ()>::new();
    for parameter in parameters {
        let Some(name_token) = parameter.name() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed callable parameter has no name",
                parameter.origin(),
            ));
            continue;
        };
        let name = name_token.text().to_owned();
        let name_origin = SourceSpan::from_range(name_token.text_range());
        if names.insert(name.clone(), ()).is_some() {
            diagnostics.push(Diagnostic::duplicate_callable_parameter(&name, name_origin));
            continue;
        }
        let Some(type_syntax) = parameter.param_type() else {
            diagnostics.push(Diagnostic::invalid_callable(
                callable,
                &format!("a type for parameter `{name}`"),
                parameter.origin(),
            ));
            continue;
        };
        let Some(kind) = types.resolve_type(&type_syntax, &name, diagnostics) else {
            continue;
        };
        parsed.push(CallableParameter {
            name,
            kind,
            default: parameter.default_value(),
            origin: parameter.origin(),
        });
    }
    if parsed.len() > MAX_CALLABLE_PARAMETERS {
        diagnostics.push(Diagnostic::callable_budget_exceeded(
            parsed
                .last()
                .map_or(SourceSpan::empty(0), |parameter| parameter.origin),
        ));
    }
    parsed
}

pub(super) fn validate_argument_shape(
    callable: &str,
    parameters: &[CallableParameter],
    call: &syntax::CallExpression,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Option<syntax::Expression>> {
    let mut bound = vec![None; parameters.len()];
    let mut positional_index = 0_usize;
    let mut saw_named = false;
    for argument in call.arguments() {
        let origin = argument.origin();
        let Some(value) = argument.value() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed call argument has no value",
                origin,
            ));
            continue;
        };
        if let Some(name_token) = argument.name() {
            saw_named = true;
            let name = name_token.text();
            let Some(index) = parameters
                .iter()
                .position(|parameter| parameter.name == name)
            else {
                diagnostics.push(Diagnostic::unknown_callable_argument(
                    callable, name, origin,
                ));
                continue;
            };
            if bound[index].replace(value).is_some() {
                diagnostics.push(Diagnostic::duplicate_callable_argument(
                    callable, name, origin,
                ));
            }
        } else {
            if saw_named {
                diagnostics.push(Diagnostic::invalid_callable_argument_order(origin));
            }
            if positional_index >= parameters.len() {
                diagnostics.push(Diagnostic::unknown_callable_argument(
                    callable,
                    &format!("#{}", positional_index + 1),
                    origin,
                ));
                positional_index += 1;
                continue;
            }
            let name = &parameters[positional_index].name;
            if bound[positional_index].replace(value).is_some() {
                diagnostics.push(Diagnostic::duplicate_callable_argument(
                    callable, name, origin,
                ));
            }
            positional_index += 1;
        }
    }
    for (index, parameter) in parameters.iter().enumerate() {
        if bound[index].is_none() && parameter.default.is_none() {
            diagnostics.push(Diagnostic::missing_callable_argument(
                callable,
                &parameter.name,
                call.origin(),
            ));
        }
    }
    bound
}

fn validate_argument_types(
    callable: &str,
    parameters: &[CallableParameter],
    arguments: &[Option<syntax::Expression>],
    root_parameters: &IndexMap<String, InputType>,
    values: &IndexMap<String, InputType>,
    catalog: &CallableCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (parameter, argument) in parameters.iter().zip(arguments) {
        let Some(argument) = argument else {
            continue;
        };
        if let Some(found) = infer_expression_type(
            argument,
            root_parameters,
            values,
            catalog,
            Some(&parameter.kind),
            diagnostics,
        ) && !type_compatible(&parameter.kind, &found)
        {
            diagnostics.push(Diagnostic::callable_argument_type_mismatch(
                callable,
                &parameter.name,
                &parameter.kind.name(),
                &found.name(),
                argument.origin(),
            ));
        }
    }
}

fn add_lexical_loop_types(
    node: &syntax::SyntaxNode,
    call_origin: SourceSpan,
    root_parameters: &IndexMap<String, InputType>,
    values: &mut IndexMap<String, InputType>,
    catalog: &CallableCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut loops = node
        .ancestors()
        .filter_map(syntax::ForBlock::cast)
        .collect::<Vec<_>>();
    loops.reverse();
    for block in loops {
        let (Some(binding), Some(iterable)) = (block.binding(), block.iterable()) else {
            continue;
        };
        let iterable_origin = iterable.origin();
        if call_origin.start() >= iterable_origin.start()
            && call_origin.end() <= iterable_origin.end()
        {
            continue;
        }
        if let Some(InputType::List(item)) = infer_expression_type(
            &iterable,
            root_parameters,
            values,
            catalog,
            None,
            diagnostics,
        ) {
            values.insert(binding.text().to_owned(), *item);
        }
    }
    let mut comprehensions = node
        .ancestors()
        .filter_map(syntax::ListComprehension::cast)
        .collect::<Vec<_>>();
    comprehensions.reverse();
    for comprehension in comprehensions {
        let (Some(binding), Some(iterable)) = (comprehension.binding(), comprehension.iterable())
        else {
            continue;
        };
        let iterable_origin = iterable.origin();
        if call_origin.start() >= iterable_origin.start()
            && call_origin.end() <= iterable_origin.end()
        {
            continue;
        }
        if let Some(InputType::List(item)) = infer_expression_type(
            &iterable,
            root_parameters,
            values,
            catalog,
            None,
            diagnostics,
        ) {
            values.insert(binding.text().to_owned(), *item);
        }
    }
}

fn infer_expression_type(
    expression: &syntax::Expression,
    parameters: &IndexMap<String, InputType>,
    values: &IndexMap<String, InputType>,
    catalog: &CallableCatalog,
    expected: Option<&InputType>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<InputType> {
    lower_expression(
        expression,
        parameters,
        values,
        &catalog.types,
        Some(catalog),
        expected,
        diagnostics,
    )
    .map(|plan| plan.kind().clone())
}

fn validate_call_context(
    spec: CallableSpecRef<'_>,
    node: &syntax::SyntaxNode,
    origin: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let block_call = node
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::BlockCall);
    let direct_inline_interpolation = node.parent().is_some_and(|parent| {
        parent.kind() == SyntaxKind::Expression
            && parent
                .parent()
                .is_some_and(|grandparent| grandparent.kind() == SyntaxKind::ValueInterpolation)
    });
    match (block_call, direct_inline_interpolation, spec) {
        (true, _, CallableSpecRef::Component(component))
            if component.kind == syntax::ComponentKind::Blocks => {}
        (true, _, found) => diagnostics.push(Diagnostic::callable_kind_mismatch(
            callable_name(found),
            "a blocks component",
            found.kind_name(),
            origin,
        )),
        (false, true, CallableSpecRef::Component(component))
            if component.kind == syntax::ComponentKind::Inline => {}
        (false, true, CallableSpecRef::Component(component)) => {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                &component.name,
                "an inline component or data function",
                "a blocks component",
                origin,
            ))
        }
        (false, _, CallableSpecRef::Function(_)) => {}
        (false, _, found) => diagnostics.push(Diagnostic::callable_kind_mismatch(
            callable_name(found),
            "a data function",
            found.kind_name(),
            origin,
        )),
    }
}

fn callable_name(spec: CallableSpecRef<'_>) -> &str {
    match spec {
        CallableSpecRef::Function(spec) => &spec.name,
        CallableSpecRef::Component(spec) => &spec.name,
    }
}

fn callable_owner(node: &syntax::SyntaxNode) -> Option<String> {
    node.ancestors()
        .skip(1)
        .find_map(|ancestor| match ancestor.kind() {
            SyntaxKind::FunctionDeclaration => syntax::FunctionDeclaration::cast(ancestor)
                .and_then(|declaration| declaration.name())
                .map(|token| token.text().to_owned()),
            SyntaxKind::ComponentDeclaration => syntax::ComponentDeclaration::cast(ancestor)
                .and_then(|declaration| declaration.name())
                .map(|token| token.text().to_owned()),
            _ => None,
        })
}

fn validate_acyclic(
    edges: &IndexMap<String, Vec<String>>,
    catalog: &CallableCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum Mark {
        Visiting,
        Complete,
    }

    fn visit(
        name: &str,
        edges: &IndexMap<String, Vec<String>>,
        catalog: &CallableCatalog,
        marks: &mut IndexMap<String, Mark>,
        stack: &mut Vec<String>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if marks.get(name) == Some(&Mark::Complete) {
            return;
        }
        if marks.get(name) == Some(&Mark::Visiting) {
            let start = stack.iter().position(|entry| entry == name).unwrap_or(0);
            let mut cycle = stack[start..].to_vec();
            cycle.push(name.to_owned());
            let origin = catalog
                .function(name)
                .map(|spec| spec.origin)
                .or_else(|| catalog.component(name).map(|spec| spec.origin))
                .unwrap_or(SourceSpan::empty(0));
            diagnostics.push(Diagnostic::recursive_callable(&cycle.join(" -> "), origin));
            return;
        }
        marks.insert(name.to_owned(), Mark::Visiting);
        stack.push(name.to_owned());
        if let Some(called) = edges.get(name) {
            for called in called {
                visit(called, edges, catalog, marks, stack, diagnostics);
            }
        }
        stack.pop();
        marks.insert(name.to_owned(), Mark::Complete);
    }

    let mut marks = IndexMap::new();
    let mut stack = Vec::new();
    for name in edges.keys() {
        visit(name, edges, catalog, &mut marks, &mut stack, diagnostics);
    }
}
