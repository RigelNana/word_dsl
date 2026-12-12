use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
use crate::source::SourceSpan;
use crate::syntax::{self, SyntaxKind};

use super::InputType;
use super::expression::{lower_expression, type_compatible};
use super::type_catalog::TypeCatalog;

pub(super) const MAX_CALLABLES: usize = 1_024;
pub(super) const MAX_CALLABLE_PARAMETERS: usize = 64;
const MAX_CALL_GRAPH_EDGES: usize = 10_000;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct CallableKey {
    pub(super) module: ModuleId,
    pub(super) name: String,
}

impl CallableKey {
    pub(super) fn new(module: ModuleId, name: impl Into<String>) -> Self {
        Self {
            module,
            name: name.into(),
        }
    }
}

#[derive(Clone)]
pub(super) struct CallableParameter {
    pub(super) name: String,
    pub(super) kind: InputType,
    pub(super) default: Option<syntax::Expression>,
    pub(super) origin: SourceSpan,
}

#[derive(Clone)]
pub(super) struct FunctionSpec {
    pub(super) owner: ModuleId,
    pub(super) name: String,
    pub(super) parameters: Vec<CallableParameter>,
    pub(super) return_type: InputType,
    pub(super) body: syntax::Expression,
    pub(super) origin: SourceSpan,
}

#[derive(Clone)]
pub(super) struct ComponentSpec {
    pub(super) owner: ModuleId,
    pub(super) name: String,
    pub(super) parameters: Vec<CallableParameter>,
    pub(super) kind: syntax::ComponentKind,
    pub(super) has_children_slot: bool,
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

    pub(super) fn name(self) -> &'a str {
        match self {
            Self::Function(spec) => &spec.name,
            Self::Component(spec) => &spec.name,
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
    functions: IndexMap<CallableKey, FunctionSpec>,
    components: IndexMap<CallableKey, ComponentSpec>,
    types: TypeCatalog,
}

impl CallableCatalog {
    pub(super) fn build_graph(
        graph: &ModuleGraph,
        types: &TypeCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut catalog = Self {
            functions: IndexMap::new(),
            components: IndexMap::new(),
            types: types.clone(),
        };

        let mut declaration_count = 0_usize;
        for &module_id in graph.evaluation_order() {
            let parse = graph.module(module_id).parse();
            let scope = [module_id];
            let file_id = module_id.raw();

            for declaration in parse.functions() {
                declaration_count += 1;
                let decl_origin = declaration.origin().with_file_id(file_id);
                let Some(name_token) = declaration.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed function declaration has no name",
                        decl_origin,
                    ));
                    continue;
                };
                let name = name_token.text().to_owned();
                let name_origin =
                    SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
                let key = CallableKey::new(module_id, name.clone());
                if catalog.contains(&key) {
                    diagnostics.push(Diagnostic::duplicate_callable(&name, name_origin));
                    continue;
                }
                let parameters = Self::parse_parameters(
                    module_id,
                    graph,
                    &name,
                    declaration.parameters(),
                    types,
                    diagnostics,
                );
                let Some(return_syntax) = declaration.return_type() else {
                    diagnostics.push(Diagnostic::invalid_callable(
                        &name,
                        "a data return type",
                        decl_origin,
                    ));
                    continue;
                };
                let Some(return_type) =
                    types.resolve_type(&scope, graph, &return_syntax, &name, diagnostics)
                else {
                    continue;
                };
                let Some(body) = declaration.body() else {
                    diagnostics.push(Diagnostic::invalid_callable(
                        &name,
                        "one pure expression body",
                        decl_origin,
                    ));
                    continue;
                };
                catalog.functions.insert(
                    key,
                    FunctionSpec {
                        owner: module_id,
                        name,
                        parameters,
                        return_type,
                        body,
                        origin: decl_origin,
                    },
                );
            }

            for declaration in parse.components() {
                declaration_count += 1;
                let decl_origin = declaration.origin().with_file_id(file_id);
                let Some(name_token) = declaration.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed component declaration has no name",
                        decl_origin,
                    ));
                    continue;
                };
                let name = name_token.text().to_owned();
                let name_origin =
                    SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
                let key = CallableKey::new(module_id, name.clone());
                if catalog.contains(&key) {
                    diagnostics.push(Diagnostic::duplicate_callable(&name, name_origin));
                    continue;
                }
                let parameters = Self::parse_parameters(
                    module_id,
                    graph,
                    &name,
                    declaration.parameters(),
                    types,
                    diagnostics,
                );
                let Some(kind) = declaration.kind() else {
                    diagnostics.push(Diagnostic::invalid_callable(
                        &name,
                        "a `blocks` or `inline` result kind",
                        decl_origin,
                    ));
                    continue;
                };
                let has_children_slot = kind == syntax::ComponentKind::Blocks
                    && declaration.blocks().any(|block| {
                        block
                            .syntax()
                            .descendants()
                            .any(|node| node.kind() == SyntaxKind::ChildrenDirective)
                    });
                catalog.components.insert(
                    key,
                    ComponentSpec {
                        owner: module_id,
                        name,
                        parameters,
                        kind,
                        has_children_slot,
                        declaration: declaration.clone(),
                        origin: decl_origin,
                    },
                );
            }
        }

        if declaration_count > MAX_CALLABLES {
            diagnostics.push(Diagnostic::callable_budget_exceeded(SourceSpan::empty(0)));
        }
        catalog
    }

    pub(super) fn validate_graph(
        &self,
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        self.validate_calls_and_graph(graph, parameters, module_bindings, diagnostics);
        self.validate_function_types(graph, parameters, module_bindings, diagnostics);
    }

    pub(super) fn function(&self, key: &CallableKey) -> Option<&FunctionSpec> {
        self.functions.get(key)
    }

    pub(super) fn component(&self, key: &CallableKey) -> Option<&ComponentSpec> {
        self.components.get(key)
    }

    pub(super) fn get(&self, key: &CallableKey) -> Option<CallableSpecRef<'_>> {
        self.function(key)
            .map(CallableSpecRef::Function)
            .or_else(|| self.component(key).map(CallableSpecRef::Component))
    }

    pub(super) fn resolve_call(
        &self,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        call: &syntax::CallExpression,
    ) -> Result<(CallableKey, CallableSpecRef<'_>), Diagnostic> {
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        if let Some((parts, span)) = call.qualified_callee() {
            let stamped_span = span.with_file_id(file_id);
            if parts.len() == 2 {
                let alias = &parts[0];
                let name = &parts[1];
                let Some(target_mod) = graph.resolve_alias_in_scope(scope, alias) else {
                    return Err(Diagnostic::unknown_import_alias(alias, stamped_span));
                };
                let key = CallableKey::new(target_mod, name.clone());
                if let Some(spec) = self.get(&key) {
                    return Ok((key, spec));
                }
                return Err(Diagnostic::unknown_callable(
                    &format!("{alias}.{name}"),
                    stamped_span,
                ));
            }
            return Err(Diagnostic::unknown_callable(&parts.join("."), stamped_span));
        }

        let Some(callee) = call.callee() else {
            return Err(Diagnostic::internal_invariant(
                "parsed call expression has no callee",
                call.origin().with_file_id(file_id),
            ));
        };
        let name = callee.text();
        for &module_id in scope {
            let key = CallableKey::new(module_id, name);
            if let Some(spec) = self.get(&key) {
                return Ok((key, spec));
            }
        }
        Err(Diagnostic::unknown_callable(
            name,
            SourceSpan::from_range(callee.text_range()).with_file_id(file_id),
        ))
    }

    fn contains(&self, key: &CallableKey) -> bool {
        self.functions.contains_key(key) || self.components.contains_key(key)
    }

    fn scope_binding_types(
        scope: &[ModuleId],
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
    ) -> IndexMap<String, InputType> {
        let mut values = IndexMap::new();
        for &module_id in scope.iter().rev() {
            for ((owner, name), kind) in module_bindings {
                if *owner == module_id {
                    values.insert(name.clone(), kind.clone());
                }
            }
        }
        values
    }

    fn validate_calls_and_graph(
        &self,
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut edges = IndexMap::<CallableKey, Vec<CallableKey>>::new();
        for key in self.functions.keys().chain(self.components.keys()) {
            edges.insert(key.clone(), Vec::new());
        }
        let mut edge_count = 0_usize;

        for &module_id in graph.evaluation_order() {
            let parse = graph.module(module_id).parse();
            let file_id = module_id.raw();
            let static_scope = graph.static_scope(module_id);
            let before = diagnostics.len();

            for node in parse.syntax().descendants() {
                if node.kind() == SyntaxKind::ChildrenDirective {
                    let inside_blocks_component = node.ancestors().skip(1).any(|ancestor| {
                        syntax::ComponentDeclaration::cast(ancestor)
                            .is_some_and(|decl| decl.kind() == Some(syntax::ComponentKind::Blocks))
                    });
                    if !inside_blocks_component {
                        diagnostics.push(Diagnostic::children_outside_component(
                            SourceSpan::from_range(node.text_range()).with_file_id(file_id),
                        ));
                    }
                    continue;
                }

                let Some(call) = syntax::CallExpression::cast(node.clone()) else {
                    continue;
                };
                let owner = Self::callable_owner(module_id, &node);
                let call_scope: &[ModuleId] = if owner.is_some() {
                    std::slice::from_ref(&module_id)
                } else {
                    &static_scope
                };
                let (target_key, spec) = match self.resolve_call(call_scope, graph, &call) {
                    Ok(resolved) => resolved,
                    Err(error) => {
                        diagnostics.push(error);
                        continue;
                    }
                };
                let display_name = call
                    .callee_display()
                    .map_or_else(|| spec.name().to_owned(), |(name, _)| name);
                let arguments = Self::validate_argument_shape(
                    &display_name,
                    spec.parameters(),
                    &call,
                    diagnostics,
                );
                Self::validate_call_context(
                    spec,
                    &node,
                    call.origin().with_file_id(file_id),
                    diagnostics,
                );

                if let Some(block_call) = node.parent().and_then(syntax::BlockCall::cast)
                    && let Some(body) = block_call.body()
                {
                    let accepts_body = matches!(
                        spec,
                        CallableSpecRef::Component(component)
                            if component.kind == syntax::ComponentKind::Blocks
                                && component.has_children_slot
                    );
                    if !accepts_body {
                        diagnostics.push(Diagnostic::unexpected_component_body(
                            &display_name,
                            body.origin().with_file_id(file_id),
                        ));
                    }
                }

                if owner
                    .as_ref()
                    .is_none_or(|owner| !self.functions.contains_key(owner))
                {
                    let mut values = Self::scope_binding_types(call_scope, module_bindings);
                    if let Some(component) = owner.as_ref().and_then(|owner| self.component(owner))
                    {
                        values.extend(
                            component
                                .parameters
                                .iter()
                                .map(|parameter| (parameter.name.clone(), parameter.kind.clone())),
                        );
                    }
                    self.add_lexical_loop_types(
                        &node,
                        call.origin(),
                        call_scope,
                        graph,
                        parameters,
                        &mut values,
                        module_bindings,
                        diagnostics,
                    );
                    self.validate_argument_types(
                        &display_name,
                        spec.parameters(),
                        &arguments,
                        call_scope,
                        graph,
                        parameters,
                        &values,
                        module_bindings,
                        diagnostics,
                    );
                }

                if let Some(owner) = owner {
                    let entry = edges
                        .get_mut(&owner)
                        .expect("every callable owner is catalogued before graph construction");
                    if !entry.contains(&target_key) {
                        entry.push(target_key);
                        edge_count += 1;
                    }
                }
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);
        }

        if edge_count > MAX_CALL_GRAPH_EDGES {
            diagnostics.push(Diagnostic::callable_budget_exceeded(SourceSpan::empty(0)));
            return;
        }
        self.validate_acyclic(&edges, diagnostics);
    }

    fn validate_function_types(
        &self,
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for function in self.functions.values() {
            let scope = [function.owner];
            let before = diagnostics.len();
            self.validate_parameter_defaults(
                &scope,
                graph,
                &function.name,
                &function.parameters,
                module_bindings,
                diagnostics,
            );
            let mut values = Self::scope_binding_types(&scope, module_bindings);
            values.extend(
                function
                    .parameters
                    .iter()
                    .map(|parameter| (parameter.name.clone(), parameter.kind.clone())),
            );
            if let Some(found) = self.infer_expression_type(
                &function.body,
                &scope,
                graph,
                parameters,
                &values,
                module_bindings,
                Some(&function.return_type),
                diagnostics,
            ) && !type_compatible(&function.return_type, &found)
            {
                diagnostics.push(Diagnostic::callable_return_type_mismatch(
                    &function.name,
                    &function.return_type.name(),
                    &found.name(),
                    function.body.origin().with_file_id(function.owner.raw()),
                ));
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, function.owner);
        }
        for component in self.components.values() {
            let scope = [component.owner];
            let before = diagnostics.len();
            self.validate_parameter_defaults(
                &scope,
                graph,
                &component.name,
                &component.parameters,
                module_bindings,
                diagnostics,
            );
            ModuleGraph::stamp_diagnostics(diagnostics, before, component.owner);
        }
    }

    fn validate_parameter_defaults(
        &self,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        callable: &str,
        parameters: &[CallableParameter],
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut earlier = IndexMap::new();
        let empty_parameters = IndexMap::new();
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        for parameter in parameters {
            if let Some(default) = &parameter.default
                && let Some(found) = self.infer_expression_type(
                    default,
                    scope,
                    graph,
                    &empty_parameters,
                    &earlier,
                    module_bindings,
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
                    default.origin().with_file_id(file_id),
                ));
            }
            earlier.insert(parameter.name.clone(), parameter.kind.clone());
        }
    }

    fn parse_parameters(
        module_id: ModuleId,
        graph: &ModuleGraph,
        callable: &str,
        parameters: impl IntoIterator<Item = syntax::CallableParameter>,
        types: &TypeCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<CallableParameter> {
        let scope = [module_id];
        let file_id = module_id.raw();
        let mut parsed = Vec::new();
        let mut names = IndexMap::<String, ()>::new();
        for parameter in parameters {
            let param_origin = parameter.origin().with_file_id(file_id);
            let Some(name_token) = parameter.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed callable parameter has no name",
                    param_origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_origin = SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
            if names.insert(name.clone(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_callable_parameter(&name, name_origin));
                continue;
            }
            let Some(type_syntax) = parameter.param_type() else {
                diagnostics.push(Diagnostic::invalid_callable(
                    callable,
                    &format!("a type for parameter `{name}`"),
                    param_origin,
                ));
                continue;
            };
            let Some(kind) = types.resolve_type(&scope, graph, &type_syntax, &name, diagnostics)
            else {
                continue;
            };
            parsed.push(CallableParameter {
                name,
                kind,
                default: parameter.default_value(),
                origin: param_origin,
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

    #[allow(clippy::too_many_arguments)]
    fn validate_argument_types(
        &self,
        callable: &str,
        parameters: &[CallableParameter],
        arguments: &[Option<syntax::Expression>],
        scope: &[ModuleId],
        graph: &ModuleGraph,
        root_parameters: &IndexMap<String, InputType>,
        values: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        for (parameter, argument) in parameters.iter().zip(arguments) {
            let Some(argument) = argument else {
                continue;
            };
            if let Some(found) = self.infer_expression_type(
                argument,
                scope,
                graph,
                root_parameters,
                values,
                module_bindings,
                Some(&parameter.kind),
                diagnostics,
            ) && !type_compatible(&parameter.kind, &found)
            {
                diagnostics.push(Diagnostic::callable_argument_type_mismatch(
                    callable,
                    &parameter.name,
                    &parameter.kind.name(),
                    &found.name(),
                    argument.origin().with_file_id(file_id),
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_lexical_loop_types(
        &self,
        node: &syntax::SyntaxNode,
        call_origin: SourceSpan,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        root_parameters: &IndexMap<String, InputType>,
        values: &mut IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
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
            if let Some(InputType::List(item)) = self.infer_expression_type(
                &iterable,
                scope,
                graph,
                root_parameters,
                values,
                module_bindings,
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
            let (Some(binding), Some(iterable)) =
                (comprehension.binding(), comprehension.iterable())
            else {
                continue;
            };
            let iterable_origin = iterable.origin();
            if call_origin.start() >= iterable_origin.start()
                && call_origin.end() <= iterable_origin.end()
            {
                continue;
            }
            if let Some(InputType::List(item)) = self.infer_expression_type(
                &iterable,
                scope,
                graph,
                root_parameters,
                values,
                module_bindings,
                None,
                diagnostics,
            ) {
                values.insert(binding.text().to_owned(), *item);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_expression_type(
        &self,
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        values: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        expected: Option<&InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InputType> {
        lower_expression(
            expression,
            scope,
            graph,
            parameters,
            values,
            module_bindings,
            &self.types,
            Some(self),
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
                found.name(),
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
                found.name(),
                "a data function",
                found.kind_name(),
                origin,
            )),
        }
    }

    fn callable_owner(module_id: ModuleId, node: &syntax::SyntaxNode) -> Option<CallableKey> {
        node.ancestors()
            .skip(1)
            .find_map(|ancestor| match ancestor.kind() {
                SyntaxKind::FunctionDeclaration => syntax::FunctionDeclaration::cast(ancestor)
                    .and_then(|declaration| declaration.name())
                    .map(|token| CallableKey::new(module_id, token.text())),
                SyntaxKind::ComponentDeclaration => syntax::ComponentDeclaration::cast(ancestor)
                    .and_then(|declaration| declaration.name())
                    .map(|token| CallableKey::new(module_id, token.text())),
                _ => None,
            })
    }

    fn validate_acyclic(
        &self,
        edges: &IndexMap<CallableKey, Vec<CallableKey>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut marks = IndexMap::new();
        let mut stack = Vec::new();
        for key in edges.keys() {
            self.visit_cycle(key, edges, &mut marks, &mut stack, diagnostics);
        }
    }

    fn visit_cycle(
        &self,
        key: &CallableKey,
        edges: &IndexMap<CallableKey, Vec<CallableKey>>,
        marks: &mut IndexMap<CallableKey, u8>,
        stack: &mut Vec<CallableKey>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if marks.get(key) == Some(&2) {
            return;
        }
        if marks.get(key) == Some(&1) {
            let start = stack.iter().position(|entry| entry == key).unwrap_or(0);
            let mut cycle: Vec<&str> = stack[start..]
                .iter()
                .map(|entry| entry.name.as_str())
                .collect();
            cycle.push(key.name.as_str());
            let origin = self
                .function(key)
                .map(|spec| spec.origin)
                .or_else(|| self.component(key).map(|spec| spec.origin))
                .unwrap_or(SourceSpan::empty(0));
            diagnostics.push(Diagnostic::recursive_callable(&cycle.join(" -> "), origin));
            return;
        }
        marks.insert(key.clone(), 1);
        stack.push(key.clone());
        if let Some(called) = edges.get(key) {
            for called in called {
                self.visit_cycle(called, edges, marks, stack, diagnostics);
            }
        }
        stack.pop();
        marks.insert(key.clone(), 2);
    }
}
