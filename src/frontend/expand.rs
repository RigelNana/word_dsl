use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::module::{MAX_MODULE_DEPTH, ModuleGraph, ModuleId};
use crate::source::{SourceSpan, TextProvenance};
use crate::syntax::{self, SyntaxKind};

use super::callable::{CallableCatalog, CallableSpecRef};
use super::eval::{EvalEnvironment, ExpressionEngine};
use super::input::InputValue;
use super::match_plan::MatchPlanCatalog;

const MAX_EXPANDED_BLOCKS: usize = 50_000;
const MAX_EXPANSION_DEPTH: usize = 128;

pub(crate) type ExpansionId = u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ExpansionScope {
    pub(crate) source: ModuleId,
    pub(crate) parent_instance: Option<ExpansionId>,
}

#[derive(Clone, Copy)]
enum ExpansionContext {
    Blocks,
    List,
    Table,
    TableRow,
}

impl ExpansionContext {
    fn accepts(self, node: syntax::SyntaxNode) -> bool {
        match self {
            Self::Blocks => syntax::Block::cast(node).is_some(),
            Self::List => syntax::ListEntry::cast(node).is_some(),
            Self::Table => syntax::TableItem::cast(node).is_some(),
            Self::TableRow => syntax::TableRowItem::cast(node).is_some(),
        }
    }
}

#[derive(Clone)]
struct ExpandedSyntaxNode {
    node: syntax::SyntaxNode,
    instance: ExpansionId,
}

#[derive(Clone)]
pub(crate) struct ExpandedBlock {
    block: syntax::Block,
    instance: ExpansionId,
}

impl ExpandedBlock {
    pub(crate) fn into_parts(self) -> (syntax::Block, ExpansionId) {
        (self.block, self.instance)
    }
}

#[derive(Clone)]
pub(crate) struct ExpandedTableItem {
    item: syntax::TableItem,
    instance: ExpansionId,
}

impl ExpandedTableItem {
    pub(crate) fn into_parts(self) -> (syntax::TableItem, ExpansionId) {
        (self.item, self.instance)
    }
}

#[derive(Clone)]
pub(crate) struct ExpandedTableRowItem {
    item: syntax::TableRowItem,
    instance: ExpansionId,
}

impl ExpandedTableRowItem {
    pub(crate) fn into_parts(self) -> (syntax::TableRowItem, ExpansionId) {
        (self.item, self.instance)
    }
}

#[derive(Clone)]
pub(crate) struct ExpandedListEntry {
    entry: syntax::ListEntry,
    instance: ExpansionId,
}

impl ExpandedListEntry {
    pub(crate) fn into_parts(self) -> (syntax::ListEntry, ExpansionId) {
        (self.entry, self.instance)
    }
}

#[derive(Clone)]
pub(crate) struct ExpandedInline {
    sequence: syntax::InlineSequence,
    instance: ExpansionId,
}

impl ExpandedInline {
    pub(crate) fn into_parts(self) -> (syntax::InlineSequence, ExpansionId) {
        (self.sequence, self.instance)
    }
}

struct ActiveChildren {
    blocks: Vec<syntax::Block>,
    caller_scope: ExpansionScope,
    caller_locals: Vec<(String, InputValue)>,
}

/// Fully checked evaluator output consumed while surface syntax is erased into Core.
pub(crate) struct Evaluation {
    interpolations: IndexMap<(ExpansionId, SourceSpan), String>,
    constructor_values: IndexMap<(ExpansionId, SourceSpan), InputValue>,
    expansions: IndexMap<(ExpansionId, SourceSpan), Vec<ExpandedSyntaxNode>>,
    inline_expansions: IndexMap<(ExpansionId, SourceSpan), ExpandedInline>,
    instance_scopes: Vec<ExpansionScope>,
}

impl Evaluation {
    pub(crate) const fn root_instance() -> ExpansionId {
        0
    }

    pub(crate) fn module_of(&self, instance: ExpansionId) -> ModuleId {
        self.instance_scopes
            .get(instance as usize)
            .map_or(ModuleId::ROOT, |scope| scope.source)
    }

    pub(crate) fn scope_chain(&self, instance: ExpansionId) -> Vec<ModuleId> {
        let mut chain = Vec::new();
        let mut cursor = Some(instance);
        while let Some(id) = cursor {
            let Some(scope) = self.instance_scopes.get(id as usize) else {
                break;
            };
            if !chain.contains(&scope.source) {
                chain.push(scope.source);
            }
            if chain.len() > MAX_MODULE_DEPTH {
                break;
            }
            cursor = scope.parent_instance;
        }
        if chain.is_empty() {
            chain.push(ModuleId::ROOT);
        }
        chain
    }

    pub(crate) fn expanded_blocks(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<Vec<ExpandedBlock>> {
        self.expansions.get(&(instance, origin)).map(|expanded| {
            expanded
                .iter()
                .map(|expanded| ExpandedBlock {
                    block: syntax::Block::cast(expanded.node.clone())
                        .expect("block expansion only contains block syntax"),
                    instance: expanded.instance,
                })
                .collect()
        })
    }

    pub(crate) fn expanded_table_items(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<Vec<ExpandedTableItem>> {
        self.expansions.get(&(instance, origin)).map(|expanded| {
            expanded
                .iter()
                .map(|expanded| ExpandedTableItem {
                    item: syntax::TableItem::cast(expanded.node.clone())
                        .expect("table expansion only contains table-item syntax"),
                    instance: expanded.instance,
                })
                .collect()
        })
    }

    pub(crate) fn expanded_table_row_items(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<Vec<ExpandedTableRowItem>> {
        self.expansions.get(&(instance, origin)).map(|expanded| {
            expanded
                .iter()
                .map(|expanded| ExpandedTableRowItem {
                    item: syntax::TableRowItem::cast(expanded.node.clone())
                        .expect("table-row expansion only contains table-row-item syntax"),
                    instance: expanded.instance,
                })
                .collect()
        })
    }

    pub(crate) fn expanded_list_entries(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<Vec<ExpandedListEntry>> {
        self.expansions.get(&(instance, origin)).map(|expanded| {
            expanded
                .iter()
                .map(|expanded| ExpandedListEntry {
                    entry: syntax::ListEntry::cast(expanded.node.clone())
                        .expect("list expansion only contains list-entry syntax"),
                    instance: expanded.instance,
                })
                .collect()
        })
    }

    pub(crate) fn expanded_inline(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<ExpandedInline> {
        self.inline_expansions.get(&(instance, origin)).cloned()
    }

    pub(crate) fn interpolation(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<(&str, TextProvenance)> {
        let text = self.interpolations.get(&(instance, origin))?;
        let stamped = origin.with_file_id(self.module_of(instance).raw());
        let mut provenance = TextProvenance::new();
        provenance.push(0, text.len(), stamped);
        Some((text, provenance))
    }

    pub(crate) fn constructor_bool(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<bool> {
        match self.constructor_values.get(&(instance, origin)) {
            Some(InputValue::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn constructor_string(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<&str> {
        match self.constructor_values.get(&(instance, origin)) {
            Some(InputValue::String(value)) => Some(value.as_str()),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self {
            interpolations: IndexMap::new(),
            constructor_values: IndexMap::new(),
            expansions: IndexMap::new(),
            inline_expansions: IndexMap::new(),
            instance_scopes: vec![ExpansionScope {
                source: ModuleId::ROOT,
                parent_instance: None,
            }],
        }
    }
}

pub(super) struct ExpansionPlanner<'a> {
    graph: &'a ModuleGraph,
    params: &'a IndexMap<String, InputValue>,
    bindings: &'a IndexMap<(ModuleId, String), InputValue>,
    callables: &'a CallableCatalog,
    interpolations: IndexMap<(ExpansionId, SourceSpan), String>,
    constructor_values: IndexMap<(ExpansionId, SourceSpan), InputValue>,
    match_plans: MatchPlanCatalog,
    expansions: IndexMap<(ExpansionId, SourceSpan), Vec<ExpandedSyntaxNode>>,
    inline_expansions: IndexMap<(ExpansionId, SourceSpan), ExpandedInline>,
    instance_scopes: Vec<ExpansionScope>,
    children_stack: Vec<ActiveChildren>,
    expanded_blocks: usize,
    expansion_exhausted: bool,
    expansion_depth: usize,
    expression_engine: ExpressionEngine,
}

impl<'a> ExpansionPlanner<'a> {
    pub(super) fn new(
        graph: &'a ModuleGraph,
        params: &'a IndexMap<String, InputValue>,
        bindings: &'a IndexMap<(ModuleId, String), InputValue>,
        callables: &'a CallableCatalog,
        expression_engine: ExpressionEngine,
        match_plans: MatchPlanCatalog,
    ) -> Self {
        Self {
            graph,
            params,
            bindings,
            callables,
            interpolations: IndexMap::new(),
            constructor_values: IndexMap::new(),
            expansions: IndexMap::new(),
            inline_expansions: IndexMap::new(),
            instance_scopes: vec![ExpansionScope {
                source: ModuleId::ROOT,
                parent_instance: None,
            }],
            children_stack: Vec::new(),
            expanded_blocks: 0,
            expansion_exhausted: false,
            expansion_depth: 0,
            match_plans,
            expression_engine,
        }
    }

    pub(super) fn into_evaluation(self) -> Evaluation {
        Evaluation {
            interpolations: self.interpolations,
            constructor_values: self.constructor_values,
            expansions: self.expansions,
            inline_expansions: self.inline_expansions,
            instance_scopes: self.instance_scopes,
        }
    }

    fn scope_of(&self, instance: ExpansionId) -> ExpansionScope {
        self.instance_scopes
            .get(instance as usize)
            .copied()
            .unwrap_or(ExpansionScope {
                source: ModuleId::ROOT,
                parent_instance: None,
            })
    }

    fn module_of(&self, instance: ExpansionId) -> ModuleId {
        self.scope_of(instance).source
    }

    fn scope_chain(&self, instance: ExpansionId) -> Vec<ModuleId> {
        let mut chain = Vec::new();
        let mut cursor = Some(instance);
        while let Some(id) = cursor {
            let Some(scope) = self.instance_scopes.get(id as usize) else {
                break;
            };
            if !chain.contains(&scope.source) {
                chain.push(scope.source);
            }
            if chain.len() > MAX_MODULE_DEPTH {
                break;
            }
            cursor = scope.parent_instance;
        }
        if chain.is_empty() {
            chain.push(ModuleId::ROOT);
        }
        chain
    }

    fn next_instance(
        &mut self,
        source: ModuleId,
        parent_instance: Option<ExpansionId>,
        origin: SourceSpan,
    ) -> Result<ExpansionId, Diagnostic> {
        let instance = u32::try_from(self.instance_scopes.len())
            .map_err(|_| Diagnostic::expansion_budget_exceeded(origin))?;
        self.instance_scopes.push(ExpansionScope {
            source,
            parent_instance,
        });
        Ok(instance)
    }

    pub(super) fn visit_node(
        &mut self,
        node: syntax::SyntaxNode,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        self.visit_node_in_context(
            node,
            ExpansionContext::Blocks,
            instance,
            locals,
            diagnostics,
        );
    }

    fn visit_node_in_context(
        &mut self,
        node: syntax::SyntaxNode,
        context: ExpansionContext,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if self.expansion_exhausted {
            return;
        }
        match node.kind() {
            SyntaxKind::Preamble
            | SyntaxKind::FunctionDeclaration
            | SyntaxKind::ComponentDeclaration => return,
            SyntaxKind::IfBlock => {
                if let Some(block) = syntax::IfBlock::cast(node) {
                    self.visit_if(block, context, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::MatchBlock => {
                if let Some(block) = syntax::MatchBlock::cast(node) {
                    self.visit_match(block, context, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::ForBlock => {
                if let Some(block) = syntax::ForBlock::cast(node) {
                    self.visit_for(block, context, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::BlockCall => {
                if let Some(call) = syntax::BlockCall::cast(node) {
                    self.visit_block_call(call, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::IncludeDirective => {
                if let Some(include) = syntax::IncludeDirective::cast(node) {
                    self.visit_include(include, context, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::ChildrenDirective => {
                if let Some(children) = syntax::ChildrenDirective::cast(node) {
                    self.visit_children(children, context, instance, diagnostics);
                }
                return;
            }
            SyntaxKind::ValueInterpolation => {
                if let Some(interpolation) = syntax::ValueInterpolation::cast(node) {
                    self.visit_interpolation(interpolation, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::NamedArgument => {
                if node
                    .parent()
                    .is_some_and(|parent| parent.kind() == SyntaxKind::ArgumentList)
                    && let Some(argument) = syntax::NamedArgument::cast(node.clone())
                {
                    self.visit_constructor_argument(&node, argument, instance, locals, diagnostics);
                }
                return;
            }
            SyntaxKind::PositionalArgument => {
                let current_mod = self.module_of(instance);
                let scope = self.scope_chain(instance);
                let grandparent_kind = node
                    .parent()
                    .and_then(|parent| parent.parent())
                    .map(|grand| grand.kind());
                if node.parent().is_some_and(|parent| {
                    parent.kind() == SyntaxKind::ArgumentList
                        && grandparent_kind != Some(SyntaxKind::CallExpression)
                }) && let Some(argument) = syntax::CallArgument::cast(node.clone())
                    && let Some(expression) = argument.value()
                    && ExpressionEngine::expression_references_runtime(
                        &expression,
                        &scope,
                        self.graph,
                        self.bindings,
                        locals,
                    )
                {
                    if matches!(
                        grandparent_kind,
                        Some(
                            SyntaxKind::Cite
                                | SyntaxKind::MathBlock
                                | SyntaxKind::InlineMath
                                | SyntaxKind::CodeBlock
                        )
                    ) {
                        match self.evaluate(&expression, instance, locals) {
                            Ok(value @ InputValue::String(_)) => {
                                self.constructor_values
                                    .insert((instance, expression.origin()), value);
                            }
                            Ok(value) => diagnostics.push(Diagnostic::invalid_expression_type(
                                "argument",
                                "string",
                                value.kind_name(),
                                expression.origin().with_file_id(current_mod.raw()),
                            )),
                            Err(error) => diagnostics.push(error),
                        }
                    } else {
                        diagnostics.push(Diagnostic::unsupported_runtime_expression(
                            expression.origin().with_file_id(current_mod.raw()),
                        ));
                    }
                }
                return;
            }
            _ => {}
        }

        let current_mod = self.module_of(instance);
        if context.accepts(node.clone())
            && !self.bump_expanded_block(
                SourceSpan::from_range(node.text_range()).with_file_id(current_mod.raw()),
                diagnostics,
            )
        {
            return;
        }

        match node.kind() {
            SyntaxKind::List => {
                for child in node.children() {
                    let child_context = if syntax::ListEntry::cast(child.clone()).is_some() {
                        ExpansionContext::List
                    } else {
                        ExpansionContext::Blocks
                    };
                    self.visit_node_in_context(child, child_context, instance, locals, diagnostics);
                }
            }
            SyntaxKind::ListItem => {
                for child in node.children() {
                    self.visit_node_in_context(
                        child,
                        ExpansionContext::Blocks,
                        instance,
                        locals,
                        diagnostics,
                    );
                }
            }
            SyntaxKind::Table => {
                for child in node.children() {
                    let child_context = if syntax::TableItem::cast(child.clone()).is_some() {
                        ExpansionContext::Table
                    } else {
                        ExpansionContext::Blocks
                    };
                    self.visit_node_in_context(child, child_context, instance, locals, diagnostics);
                }
            }
            SyntaxKind::TableHeader | SyntaxKind::TableRow => {
                for child in node.children() {
                    let child_context = if syntax::TableRowItem::cast(child.clone()).is_some() {
                        ExpansionContext::TableRow
                    } else {
                        ExpansionContext::Blocks
                    };
                    self.visit_node_in_context(child, child_context, instance, locals, diagnostics);
                }
            }
            SyntaxKind::TableCell => {
                for child in node.children() {
                    self.visit_node_in_context(
                        child,
                        ExpansionContext::Blocks,
                        instance,
                        locals,
                        diagnostics,
                    );
                }
            }
            _ => {
                for child in node.children() {
                    self.visit_node_in_context(child, context, instance, locals, diagnostics);
                }
            }
        }
    }

    fn visit_include(
        &mut self,
        include: syntax::IncludeDirective,
        context: ExpansionContext,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = include.origin();
        let current_mod = self.module_of(instance);
        let stamped_origin = origin.with_file_id(current_mod.raw());
        let Some(target_mod) = self.graph.module(current_mod).include_target(origin) else {
            self.expansions.insert((instance, origin), Vec::new());
            return;
        };
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let child_instance = match self.next_instance(target_mod, Some(instance), stamped_origin) {
            Ok(id) => id,
            Err(error) => {
                diagnostics.push(error);
                self.leave_expansion();
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        let mut expanded = Vec::new();
        if let Some(document) = self.graph.module(target_mod).parse().document() {
            for block in document.top_level_blocks() {
                let node = block.syntax().clone();
                if !context.accepts(node.clone()) {
                    continue;
                }
                self.visit_node_in_context(
                    node.clone(),
                    context,
                    child_instance,
                    locals,
                    diagnostics,
                );
                if self.expansion_exhausted {
                    break;
                }
                expanded.push(ExpandedSyntaxNode {
                    node,
                    instance: child_instance,
                });
            }
        }
        self.leave_expansion();
        self.expansions.insert((instance, origin), expanded);
    }

    fn visit_children(
        &mut self,
        children: syntax::ChildrenDirective,
        context: ExpansionContext,
        instance: ExpansionId,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = children.origin();
        let current_mod = self.module_of(instance);
        let stamped_origin = origin.with_file_id(current_mod.raw());
        let Some(active) = self.children_stack.pop() else {
            diagnostics.push(Diagnostic::children_outside_component(stamped_origin));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        };
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.children_stack.push(active);
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let child_instance = match self.next_instance(
            active.caller_scope.source,
            active.caller_scope.parent_instance,
            stamped_origin,
        ) {
            Ok(id) => id,
            Err(error) => {
                diagnostics.push(error);
                self.leave_expansion();
                self.children_stack.push(active);
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        let mut caller_locals = active.caller_locals.clone();
        let mut expanded = Vec::new();
        for block in &active.blocks {
            let node = block.syntax().clone();
            if !context.accepts(node.clone()) {
                continue;
            }
            self.visit_node_in_context(
                node.clone(),
                context,
                child_instance,
                &mut caller_locals,
                diagnostics,
            );
            if self.expansion_exhausted {
                break;
            }
            expanded.push(ExpandedSyntaxNode {
                node,
                instance: child_instance,
            });
        }
        self.leave_expansion();
        self.children_stack.push(active);
        self.expansions.insert((instance, origin), expanded);
    }

    fn visit_block_call(
        &mut self,
        call: syntax::BlockCall,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = call.origin();
        let current_mod = self.module_of(instance);
        let stamped_origin = origin.with_file_id(current_mod.raw());
        let Some(expression) = call.call() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed block component call has no call expression",
                stamped_origin,
            ));
            return;
        };
        let scope = self.scope_chain(instance);
        let (_, spec) = match self.callables.resolve_call(&scope, self.graph, &expression) {
            Ok(resolved) => resolved,
            Err(error) => {
                diagnostics.push(error);
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        let display_name = expression
            .callee_display()
            .map_or_else(|| spec.name().to_owned(), |(name, _)| name);
        let CallableSpecRef::Component(component) = spec else {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                &display_name,
                "a blocks component",
                spec.kind_name(),
                stamped_origin,
            ));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        };
        let component = component.clone();
        if component.kind != syntax::ComponentKind::Blocks {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                &display_name,
                "a blocks component",
                "an inline component",
                stamped_origin,
            ));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        if let Some(body) = call.body()
            && !component.has_children_slot
        {
            diagnostics.push(Diagnostic::unexpected_component_body(
                &display_name,
                body.origin().with_file_id(current_mod.raw()),
            ));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        if let Err(error) = self.expression_engine.enter_call(stamped_origin) {
            diagnostics.push(error);
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let caller_environment = EvalEnvironment {
            params: self.params,
            bindings: self.bindings,
            locals,
            callables: Some(self.callables),
            scope: &scope,
            graph: self.graph,
        };
        let arguments = match self.expression_engine.evaluate_call_arguments(
            &display_name,
            component.owner,
            &component.parameters,
            &expression,
            &caller_environment,
        ) {
            Ok(arguments) => arguments,
            Err(error) => {
                diagnostics.push(error);
                self.expression_engine.leave_call();
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expression_engine.leave_call();
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let child_instance = match self.next_instance(component.owner, None, stamped_origin) {
            Ok(id) => id,
            Err(error) => {
                diagnostics.push(error);
                self.leave_expansion();
                self.expression_engine.leave_call();
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        let caller_blocks = call
            .body()
            .map(|body| body.blocks().collect())
            .unwrap_or_default();
        self.children_stack.push(ActiveChildren {
            blocks: caller_blocks,
            caller_scope: self.scope_of(instance),
            caller_locals: locals.clone(),
        });
        let mut component_locals = arguments;
        let mut expanded = Vec::new();
        for block in component.blocks() {
            let node = block.syntax().clone();
            self.visit_node_in_context(
                node.clone(),
                ExpansionContext::Blocks,
                child_instance,
                &mut component_locals,
                diagnostics,
            );
            if self.expansion_exhausted {
                break;
            }
            expanded.push(ExpandedSyntaxNode {
                node,
                instance: child_instance,
            });
        }
        self.children_stack.pop();
        self.leave_expansion();
        self.expression_engine.leave_call();
        self.expansions.insert((instance, origin), expanded);
    }

    fn visit_inline_call(
        &mut self,
        interpolation: syntax::ValueInterpolation,
        expression: syntax::CallExpression,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = interpolation.origin();
        let current_mod = self.module_of(instance);
        let stamped_origin = origin.with_file_id(current_mod.raw());
        let scope = self.scope_chain(instance);
        let (_, spec) = match self.callables.resolve_call(&scope, self.graph, &expression) {
            Ok(resolved) => resolved,
            Err(error) => {
                diagnostics.push(error);
                return;
            }
        };
        let display_name = expression
            .callee_display()
            .map_or_else(|| spec.name().to_owned(), |(name, _)| name);
        let CallableSpecRef::Component(component) = spec else {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                &display_name,
                "an inline component",
                spec.kind_name(),
                stamped_origin,
            ));
            return;
        };
        let component = component.clone();
        if component.kind != syntax::ComponentKind::Inline {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                &display_name,
                "an inline component",
                "a blocks component",
                stamped_origin,
            ));
            return;
        }
        if let Err(error) = self.expression_engine.enter_call(stamped_origin) {
            diagnostics.push(error);
            return;
        }
        let caller_environment = EvalEnvironment {
            params: self.params,
            bindings: self.bindings,
            locals,
            callables: Some(self.callables),
            scope: &scope,
            graph: self.graph,
        };
        let arguments = match self.expression_engine.evaluate_call_arguments(
            &display_name,
            component.owner,
            &component.parameters,
            &expression,
            &caller_environment,
        ) {
            Ok(arguments) => arguments,
            Err(error) => {
                diagnostics.push(error);
                self.expression_engine.leave_call();
                return;
            }
        };
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expression_engine.leave_call();
            return;
        }
        let child_instance = match self.next_instance(component.owner, None, stamped_origin) {
            Ok(id) => id,
            Err(error) => {
                diagnostics.push(error);
                self.leave_expansion();
                self.expression_engine.leave_call();
                return;
            }
        };
        let mut component_locals = arguments;
        if let Some(sequence) = component.inline_body() {
            self.visit_node(
                sequence.syntax().clone(),
                child_instance,
                &mut component_locals,
                diagnostics,
            );
            self.inline_expansions.insert(
                (instance, origin),
                ExpandedInline {
                    sequence,
                    instance: child_instance,
                },
            );
        }
        self.leave_expansion();
        self.expression_engine.leave_call();
    }

    fn visit_if(
        &mut self,
        block: syntax::IfBlock,
        context: ExpansionContext,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let current_mod = self.module_of(instance);
        let stamped_origin = block.origin().with_file_id(current_mod.raw());
        let Some(condition) = block.condition() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed if block has no condition",
                stamped_origin,
            ));
            return;
        };
        let selected = match self.evaluate(&condition, instance, locals) {
            Ok(InputValue::Bool(true)) => block
                .then_nodes()
                .filter(|node| context.accepts(node.clone()))
                .collect::<Vec<_>>(),
            Ok(InputValue::Bool(false)) => block
                .else_nodes()
                .filter(|node| context.accepts(node.clone()))
                .collect::<Vec<_>>(),
            Ok(value) => {
                diagnostics.push(Diagnostic::non_boolean_condition(
                    value.kind_name(),
                    condition.origin().with_file_id(current_mod.raw()),
                ));
                Vec::new()
            }
            Err(error) => {
                diagnostics.push(error);
                Vec::new()
            }
        };
        if selected.is_empty() {
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }
        let mut expanded = Vec::with_capacity(selected.len());
        for selected in selected {
            self.visit_node_in_context(selected.clone(), context, instance, locals, diagnostics);
            if self.expansion_exhausted {
                break;
            }
            expanded.push(ExpandedSyntaxNode {
                node: selected,
                instance,
            });
        }
        self.leave_expansion();
        self.expansions.insert((instance, block.origin()), expanded);
    }

    fn visit_match(
        &mut self,
        block: syntax::MatchBlock,
        context: ExpansionContext,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let current_mod = self.module_of(instance);
        let stamped_origin = block.origin().with_file_id(current_mod.raw());
        let Some(scrutinee) = block.scrutinee() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed match block has no scrutinee",
                stamped_origin,
            ));
            return;
        };
        let value = match self.evaluate(&scrutinee, instance, locals) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                self.expansions
                    .insert((instance, block.origin()), Vec::new());
                return;
            }
        };
        let Some(plan) = self.match_plans.get(stamped_origin) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "validated match block has no typed plan",
                stamped_origin,
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        let Some((selected, binding)) = plan.select(&value) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "validated exhaustive match block selected no arm",
                stamped_origin,
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        let binding = binding.map(|(name, value)| (name.to_owned(), value.clone()));
        let Some(arm) = block.arms().nth(selected) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "typed match block plan does not align with syntax arms",
                stamped_origin,
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }
        let locals_before = locals.len();
        if let Some(binding) = binding {
            locals.push(binding);
        }
        let mut expanded = Vec::new();
        for selected in arm
            .body_nodes()
            .filter(|node| context.accepts(node.clone()))
        {
            self.visit_node_in_context(selected.clone(), context, instance, locals, diagnostics);
            if self.expansion_exhausted {
                break;
            }
            expanded.push(ExpandedSyntaxNode {
                node: selected,
                instance,
            });
        }
        locals.truncate(locals_before);
        self.leave_expansion();
        self.expansions.insert((instance, block.origin()), expanded);
    }

    fn visit_for(
        &mut self,
        block: syntax::ForBlock,
        context: ExpansionContext,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let current_mod = self.module_of(instance);
        let current_scope = self.scope_of(instance);
        let stamped_origin = block.origin().with_file_id(current_mod.raw());
        let Some(binding) = block.binding() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed for block has no binding",
                stamped_origin,
            ));
            return;
        };
        let Some(iterable) = block.iterable() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed for block has no iterable",
                stamped_origin,
            ));
            return;
        };
        let items = match self.evaluate(&iterable, instance, locals) {
            Ok(InputValue::List(items)) => items,
            Ok(value) => {
                diagnostics.push(Diagnostic::non_iterable_expression(
                    value.kind_name(),
                    iterable.origin().with_file_id(current_mod.raw()),
                ));
                Vec::new()
            }
            Err(error) => {
                diagnostics.push(error);
                Vec::new()
            }
        };
        if let Err(error) = self.expression_engine.consume_iterations(
            items.len(),
            iterable.origin().with_file_id(current_mod.raw()),
        ) {
            diagnostics.push(error);
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }
        if items.is_empty() {
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }
        if !self.enter_expansion(stamped_origin, diagnostics) {
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        }

        let body = block
            .body_nodes()
            .filter(|node| context.accepts(node.clone()))
            .collect::<Vec<_>>();
        let mut expanded = Vec::new();
        'items: for item in items {
            let child_instance = match self.next_instance(
                current_scope.source,
                current_scope.parent_instance,
                stamped_origin,
            ) {
                Ok(id) => id,
                Err(error) => {
                    diagnostics.push(error);
                    break;
                }
            };
            locals.push((binding.text().to_owned(), item));
            for body_node in &body {
                let body_node = body_node.clone();
                self.visit_node_in_context(
                    body_node.clone(),
                    context,
                    child_instance,
                    locals,
                    diagnostics,
                );
                if self.expansion_exhausted {
                    locals.pop();
                    break 'items;
                }
                expanded.push(ExpandedSyntaxNode {
                    node: body_node,
                    instance: child_instance,
                });
            }
            locals.pop();
        }
        self.leave_expansion();
        self.expansions.insert((instance, block.origin()), expanded);
    }

    fn visit_interpolation(
        &mut self,
        interpolation: syntax::ValueInterpolation,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let current_mod = self.module_of(instance);
        let stamped_origin = interpolation.origin().with_file_id(current_mod.raw());
        let Some(expression) = interpolation.expression() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed value interpolation has no expression",
                stamped_origin,
            ));
            return;
        };
        let scope = self.scope_chain(instance);
        if let Some(call) = expression.call()
            && self
                .callables
                .resolve_call(&scope, self.graph, &call)
                .is_ok_and(|(_, spec)| matches!(spec, CallableSpecRef::Component(_)))
        {
            self.visit_inline_call(interpolation, call, instance, locals, diagnostics);
            return;
        }
        match self.evaluate(&expression, instance, locals) {
            Ok(value) => match value.canonical_text() {
                Some(text) => {
                    self.interpolations
                        .insert((instance, interpolation.origin()), text);
                }
                None => diagnostics.push(Diagnostic::invalid_interpolation_type(
                    value.kind_name(),
                    stamped_origin,
                )),
            },
            Err(error) => diagnostics.push(error),
        }
    }

    fn visit_constructor_argument(
        &mut self,
        node: &syntax::SyntaxNode,
        argument: syntax::NamedArgument,
        instance: ExpansionId,
        locals: &[(String, InputValue)],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(expression) = argument.value() else {
            return;
        };
        let current_mod = self.module_of(instance);
        let scope = self.scope_chain(instance);
        let name = argument.name().map(|token| token.text().to_owned());
        let inside_table_structure = node.ancestors().any(|ancestor| {
            matches!(
                ancestor.kind(),
                SyntaxKind::TableHeader | SyntaxKind::TableRow | SyntaxKind::TableCell
            )
        });
        if inside_table_structure && name.as_deref() == Some("sdt") {
            let nested = node
                .descendants()
                .skip(1)
                .filter_map(|descendant| {
                    syntax::NamedArgument::cast(descendant.clone())
                        .map(|argument| (descendant, argument))
                })
                .collect::<Vec<_>>();
            for (nested_node, nested_argument) in nested {
                self.visit_constructor_argument(
                    &nested_node,
                    nested_argument,
                    instance,
                    locals,
                    diagnostics,
                );
            }
            return;
        }
        let inside_math = node.ancestors().any(|ancestor| {
            matches!(
                ancestor.kind(),
                SyntaxKind::MathBlock | SyntaxKind::InlineMath
            )
        });
        let inside_code = node
            .ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::CodeBlock);
        let inside_caption = node
            .ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::Caption);
        let inside_cite = node
            .ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::Cite);
        let supported_dynamic_string = (inside_math
            && matches!(name.as_deref(), Some("expr" | "number" | "label")))
            || (inside_code && matches!(name.as_deref(), Some("lang" | "source" | "title")))
            || (inside_caption
                && matches!(
                    name.as_deref(),
                    Some("label" | "prefix" | "separator" | "seq")
                ))
            || (inside_cite && matches!(name.as_deref(), Some("locator" | "prefix" | "suffix")));
        let supported_math_bool = inside_math && name.as_deref() == Some("display");
        let supported_code_bool = inside_code && name.as_deref() == Some("line_numbers");
        let inside_content_control = node.ancestors().any(|ancestor| {
            ancestor.kind() == SyntaxKind::ContentControl
                || syntax::NamedArgument::cast(ancestor).is_some_and(|argument| {
                    argument.name().is_some_and(|name| name.text() == "sdt")
                })
        });
        let supported_boolean = supported_math_bool
            || supported_code_bool
            || (inside_content_control
                && matches!(
                    name.as_deref(),
                    Some("checked" | "allow_insert_delete" | "multiline" | "temporary")
                ));
        if supported_dynamic_string {
            if ExpressionEngine::expression_references_runtime(
                &expression,
                &scope,
                self.graph,
                self.bindings,
                locals,
            ) {
                match self.evaluate(&expression, instance, locals) {
                    Ok(value @ InputValue::String(_)) => {
                        self.constructor_values
                            .insert((instance, expression.origin()), value);
                    }
                    Ok(value) => diagnostics.push(Diagnostic::invalid_expression_type(
                        "constructor argument",
                        "string",
                        value.kind_name(),
                        expression.origin().with_file_id(current_mod.raw()),
                    )),
                    Err(error) => diagnostics.push(error),
                }
            }
            return;
        }
        if !supported_boolean {
            if ExpressionEngine::expression_references_runtime(
                &expression,
                &scope,
                self.graph,
                self.bindings,
                locals,
            ) {
                diagnostics.push(Diagnostic::unsupported_runtime_expression(
                    expression.origin().with_file_id(current_mod.raw()),
                ));
            }
            return;
        }
        if ExpressionEngine::expression_is_boolean_literal(&expression) {
            return;
        }
        match self.evaluate(&expression, instance, locals) {
            Ok(value @ InputValue::Bool(_)) => {
                self.constructor_values
                    .insert((instance, expression.origin()), value);
            }
            Ok(value) => diagnostics.push(Diagnostic::invalid_expression_type(
                "constructor argument",
                "bool",
                value.kind_name(),
                expression.origin().with_file_id(current_mod.raw()),
            )),
            Err(error) => diagnostics.push(error),
        }
    }

    fn evaluate(
        &mut self,
        expression: &syntax::Expression,
        instance: ExpansionId,
        locals: &[(String, InputValue)],
    ) -> Result<InputValue, Diagnostic> {
        let scope = self.scope_chain(instance);
        self.expression_engine.evaluate(
            expression,
            &EvalEnvironment {
                params: self.params,
                bindings: self.bindings,
                locals,
                callables: Some(self.callables),
                scope: &scope,
                graph: self.graph,
            },
        )
    }

    fn enter_expansion(&mut self, origin: SourceSpan, diagnostics: &mut Vec<Diagnostic>) -> bool {
        if self.expansion_depth >= MAX_EXPANSION_DEPTH {
            diagnostics.push(Diagnostic::expansion_budget_exceeded(origin));
            self.expansion_exhausted = true;
            false
        } else {
            self.expansion_depth += 1;
            true
        }
    }

    fn leave_expansion(&mut self) {
        self.expansion_depth -= 1;
    }

    fn bump_expanded_block(
        &mut self,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> bool {
        let Some(expanded_blocks) = self.expanded_blocks.checked_add(1) else {
            diagnostics.push(Diagnostic::expansion_budget_exceeded(origin));
            self.expansion_exhausted = true;
            return false;
        };
        self.expanded_blocks = expanded_blocks;
        if self.expanded_blocks > MAX_EXPANDED_BLOCKS {
            diagnostics.push(Diagnostic::expansion_budget_exceeded(origin));
            self.expansion_exhausted = true;
            false
        } else {
            true
        }
    }
}
