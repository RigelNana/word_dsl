use indexmap::{IndexMap, IndexSet};

use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
use crate::source::SourceSpan;
use crate::syntax::{self, SyntaxKind};

use super::callable::CallableKey;
use super::type_catalog::TypeCatalog;
use super::{InputType, InputValue};

#[derive(Clone, Debug)]
enum ResolvedPattern {
    EnumVariant(String),
    None,
    Present { binding: String },
    Fallback,
}

#[derive(Clone, Debug)]
struct ResolvedArm {
    pattern: ResolvedPattern,
}

/// Validated, exhaustive pattern plan. Runtime selection never reparses source tokens.
#[derive(Clone, Debug)]
pub(super) struct ResolvedMatchPlan {
    arms: Vec<ResolvedArm>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct MatchPlanCatalog {
    plans: IndexMap<SourceSpan, ResolvedMatchPlan>,
}

impl MatchPlanCatalog {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_graph(
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        types: &TypeCatalog,
        callables: &super::callable::CallableCatalog,
        engine: &mut super::eval::ExpressionEngine,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut catalog = Self::default();
        for &module_id in graph.evaluation_order() {
            let scope = graph.static_scope(module_id);
            let values = Self::scope_binding_types(&scope, module_bindings);
            let before = diagnostics.len();
            catalog.visit_node(
                graph.module(module_id).parse().syntax().clone(),
                module_id,
                &scope,
                graph,
                parameters,
                &values,
                module_bindings,
                types,
                callables,
                engine,
                diagnostics,
            );
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);
        }
        catalog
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

    pub(super) fn get(&self, origin: SourceSpan) -> Option<&ResolvedMatchPlan> {
        self.plans.get(&origin)
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_node(
        &mut self,
        node: syntax::SyntaxNode,
        module_id: ModuleId,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        parameters: &IndexMap<String, InputType>,
        values: &IndexMap<String, InputType>,
        module_bindings: &IndexMap<(ModuleId, String), InputType>,
        types: &TypeCatalog,
        callables: &super::callable::CallableCatalog,
        engine: &mut super::eval::ExpressionEngine,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match node.kind() {
            SyntaxKind::FunctionDeclaration => return,
            SyntaxKind::ComponentDeclaration => {
                let Some(declaration) = syntax::ComponentDeclaration::cast(node) else {
                    return;
                };
                let Some(name) = declaration.name() else {
                    return;
                };
                let key = CallableKey::new(module_id, name.text());
                let Some(component) = callables.component(&key) else {
                    return;
                };
                let comp_scope = [module_id];
                let mut component_values = Self::scope_binding_types(&comp_scope, module_bindings);
                for parameter in &component.parameters {
                    component_values.insert(parameter.name.clone(), parameter.kind.clone());
                }
                for block in component.blocks() {
                    self.visit_node(
                        block.syntax().clone(),
                        module_id,
                        &comp_scope,
                        graph,
                        parameters,
                        &component_values,
                        module_bindings,
                        types,
                        callables,
                        engine,
                        diagnostics,
                    );
                }
                return;
            }
            SyntaxKind::ForBlock => {
                let Some(block) = syntax::ForBlock::cast(node) else {
                    return;
                };
                let (Some(binding), Some(iterable)) = (block.binding(), block.iterable()) else {
                    return;
                };
                let item_type = match engine.prepare(
                    &iterable,
                    scope,
                    graph,
                    parameters,
                    values,
                    Some(callables),
                    diagnostics,
                ) {
                    Some(InputType::List(item)) => Some(*item),
                    Some(found) => {
                        diagnostics.push(Diagnostic::non_iterable_expression(
                            &found.name(),
                            iterable.origin().with_file_id(module_id.raw()),
                        ));
                        None
                    }
                    None => None,
                };
                let mut scoped_values = values.clone();
                if let Some(item_type) = item_type {
                    scoped_values.insert(binding.text().to_owned(), item_type);
                }
                for body in block.body_nodes() {
                    self.visit_node(
                        body,
                        module_id,
                        scope,
                        graph,
                        parameters,
                        &scoped_values,
                        module_bindings,
                        types,
                        callables,
                        engine,
                        diagnostics,
                    );
                }
                return;
            }
            SyntaxKind::MatchBlock => {
                let Some(block) = syntax::MatchBlock::cast(node) else {
                    return;
                };
                let Some(scrutinee) = block.scrutinee() else {
                    return;
                };
                let Some(scrutinee_type) = engine.prepare(
                    &scrutinee,
                    scope,
                    graph,
                    parameters,
                    values,
                    Some(callables),
                    diagnostics,
                ) else {
                    return;
                };
                let arms = block.arms().collect::<Vec<_>>();
                let patterns = arms
                    .iter()
                    .filter_map(syntax::MatchArm::pattern)
                    .collect::<Vec<_>>();
                let stamped_origin = block.origin().with_file_id(module_id.raw());
                let plan = ResolvedMatchPlan::build(
                    scope,
                    graph,
                    types,
                    &scrutinee_type,
                    &patterns,
                    stamped_origin,
                    diagnostics,
                );
                for (index, arm) in arms.into_iter().enumerate() {
                    let mut scoped_values = values.clone();
                    if let (Some(binding), InputType::Option(item_type)) = (
                        plan.as_ref().and_then(|plan| plan.binding_name(index)),
                        &scrutinee_type,
                    ) {
                        scoped_values.insert(binding.to_owned(), item_type.as_ref().clone());
                    }
                    for body in arm.body_nodes() {
                        self.visit_node(
                            body,
                            module_id,
                            scope,
                            graph,
                            parameters,
                            &scoped_values,
                            module_bindings,
                            types,
                            callables,
                            engine,
                            diagnostics,
                        );
                    }
                }
                if let Some(plan) = plan {
                    self.plans.insert(stamped_origin, plan);
                }
                return;
            }
            _ => {}
        }

        for child in node.children() {
            self.visit_node(
                child,
                module_id,
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                callables,
                engine,
                diagnostics,
            );
        }
    }
}

impl ResolvedMatchPlan {
    pub(super) fn build(
        scope: &[ModuleId],
        graph: &ModuleGraph,
        types: &TypeCatalog,
        scrutinee: &InputType,
        patterns: &[syntax::MatchPattern],
        match_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Self> {
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        let diagnostics_before = diagnostics.len();
        let mut arms = Vec::with_capacity(patterns.len());
        let mut seen = IndexSet::<String>::new();
        let mut fallback_seen = false;

        for pattern in patterns {
            if fallback_seen {
                diagnostics.push(Diagnostic::unreachable_match_pattern(
                    pattern.origin().with_file_id(file_id),
                ));
                continue;
            }
            let Some(resolved) =
                Self::resolve_pattern(scope, graph, types, scrutinee, pattern, diagnostics)
            else {
                continue;
            };
            let key = match &resolved {
                ResolvedPattern::EnumVariant(variant) => format!("variant:{variant}"),
                ResolvedPattern::None => "none".to_owned(),
                ResolvedPattern::Present { .. } => "present".to_owned(),
                ResolvedPattern::Fallback => "fallback".to_owned(),
            };
            if !seen.insert(key) {
                let text = Self::pattern_text(pattern);
                diagnostics.push(Diagnostic::duplicate_match_pattern(
                    &text,
                    pattern.origin().with_file_id(file_id),
                ));
                continue;
            }
            fallback_seen = matches!(resolved, ResolvedPattern::Fallback);
            arms.push(ResolvedArm { pattern: resolved });
        }

        if !fallback_seen {
            match scrutinee {
                InputType::Enum(enum_key) => {
                    let enum_type = types
                        .enum_type(enum_key)
                        .expect("resolved enum type must remain in its catalog");
                    let enum_name = enum_key.display_name();
                    let missing = enum_type
                        .variants()
                        .filter(|variant| !seen.contains(&format!("variant:{variant}")))
                        .map(|variant| format!("`{enum_name}.{variant}`"))
                        .collect::<Vec<_>>();
                    if !missing.is_empty() {
                        diagnostics.push(Diagnostic::non_exhaustive_match(
                            &missing.join(", "),
                            match_origin,
                        ));
                    }
                }
                InputType::Option(_) => {
                    let mut missing = Vec::new();
                    if !seen.contains("none") {
                        missing.push("`none`");
                    }
                    if !seen.contains("present") {
                        missing.push("a present-value binding");
                    }
                    if !missing.is_empty() {
                        diagnostics.push(Diagnostic::non_exhaustive_match(
                            &missing.join(" and "),
                            match_origin,
                        ));
                    }
                }
                found => {
                    diagnostics.push(Diagnostic::invalid_match_type(&found.name(), match_origin))
                }
            }
        } else if !matches!(scrutinee, InputType::Enum(_) | InputType::Option(_)) {
            diagnostics.push(Diagnostic::invalid_match_type(
                &scrutinee.name(),
                match_origin,
            ));
        }

        (diagnostics.len() == diagnostics_before).then_some(Self { arms })
    }

    fn resolve_pattern(
        scope: &[ModuleId],
        graph: &ModuleGraph,
        types: &TypeCatalog,
        scrutinee: &InputType,
        pattern: &syntax::MatchPattern,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ResolvedPattern> {
        let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
        let origin = pattern.origin().with_file_id(file_id);
        let token = pattern.token()?;
        if token.kind() == SyntaxKind::Underscore {
            return Some(ResolvedPattern::Fallback);
        }

        match scrutinee {
            InputType::Enum(enum_key) => {
                let enum_name = enum_key.display_name();
                let variant = if let Some(variant) = pattern.dot_variant() {
                    variant
                } else if let Some(segments) = pattern.qualified_segments() {
                    match segments.as_slice() {
                        [prefix, variant]
                            if types
                                .resolve_local_enum(scope, prefix.text())
                                .is_some_and(|(resolved_key, _)| resolved_key == *enum_key) =>
                        {
                            variant.clone()
                        }
                        [alias, prefix, variant]
                            if types
                                .resolve_qualified_enum(scope, graph, alias.text(), prefix.text())
                                .is_some_and(|(resolved_key, _)| resolved_key == *enum_key) =>
                        {
                            variant.clone()
                        }
                        _ => {
                            diagnostics.push(Diagnostic::invalid_match_pattern(
                                &format!("`.variant`, `{enum_name}.variant`, or `_`"),
                                &Self::pattern_text(pattern),
                                origin,
                            ));
                            return None;
                        }
                    }
                } else {
                    diagnostics.push(Diagnostic::invalid_match_pattern(
                        &format!("`.variant`, `{enum_name}.variant`, or `_`"),
                        &Self::pattern_text(pattern),
                        origin,
                    ));
                    return None;
                };
                let enum_type = types
                    .enum_type(enum_key)
                    .expect("resolved enum type must remain in its catalog");
                if !enum_type.contains(variant.text()) {
                    diagnostics.push(Diagnostic::unknown_match_variant(
                        enum_name,
                        variant.text(),
                        origin,
                    ));
                    return None;
                }
                Some(ResolvedPattern::EnumVariant(variant.text().to_owned()))
            }
            InputType::Option(_) if token.kind() == SyntaxKind::NoneKeyword => {
                Some(ResolvedPattern::None)
            }
            InputType::Option(_) => {
                let identifiers = pattern.identifiers();
                if pattern.dot_variant().is_none()
                    && pattern.qualified_segments().is_none()
                    && identifiers.len() == 1
                {
                    Some(ResolvedPattern::Present {
                        binding: identifiers[0].text().to_owned(),
                    })
                } else {
                    diagnostics.push(Diagnostic::invalid_match_pattern(
                        "`none`, one present-value binding, or `_`",
                        &Self::pattern_text(pattern),
                        origin,
                    ));
                    None
                }
            }
            found => {
                diagnostics.push(Diagnostic::invalid_match_type(&found.name(), origin));
                None
            }
        }
    }

    pub(super) fn binding_name(&self, arm: usize) -> Option<&str> {
        let ResolvedPattern::Present { binding } = &self.arms.get(arm)?.pattern else {
            return None;
        };
        Some(binding)
    }

    pub(super) fn select<'a>(
        &'a self,
        value: &'a InputValue,
    ) -> Option<(usize, Option<(&'a str, &'a InputValue)>)> {
        for (index, arm) in self.arms.iter().enumerate() {
            match (&arm.pattern, value) {
                (ResolvedPattern::EnumVariant(expected), InputValue::Enum(found))
                    if found.variant() == expected =>
                {
                    return Some((index, None));
                }
                (ResolvedPattern::None, InputValue::Option(None)) => return Some((index, None)),
                (ResolvedPattern::Present { binding }, InputValue::Option(Some(value))) => {
                    return Some((index, Some((binding, value))));
                }
                (ResolvedPattern::Fallback, _) => return Some((index, None)),
                _ => {}
            }
        }
        None
    }

    fn pattern_text(pattern: &syntax::MatchPattern) -> String {
        if let Some(variant) = pattern.dot_variant() {
            format!(".{}", variant.text())
        } else if let Some(segments) = pattern.qualified_segments() {
            segments
                .iter()
                .map(|token| token.text())
                .collect::<Vec<_>>()
                .join(".")
        } else {
            pattern
                .token()
                .map_or("<pattern>".to_owned(), |token| token.text().to_owned())
        }
    }
}
