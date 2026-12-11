use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::source::{SourceSpan, TextProvenance};
use crate::syntax::{self, SyntaxKind};

use super::callable::CallableCatalog;
use super::eval::{
    EvalEnvironment, ExpressionEngine, evaluate_call_arguments, expression_is_boolean_literal,
    expression_references_runtime,
};
use super::input::InputValue;
use super::match_plan::MatchPlanCatalog;

const MAX_EXPANDED_BLOCKS: usize = 50_000;
const MAX_EXPANSION_DEPTH: usize = 128;

pub(crate) type ExpansionId = u32;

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

/// Fully checked evaluator output consumed while surface syntax is erased into Core.
pub(crate) struct Evaluation {
    interpolations: IndexMap<(ExpansionId, SourceSpan), String>,
    constructor_values: IndexMap<(ExpansionId, SourceSpan), InputValue>,
    expansions: IndexMap<(ExpansionId, SourceSpan), Vec<ExpandedSyntaxNode>>,
    inline_expansions: IndexMap<(ExpansionId, SourceSpan), ExpandedInline>,
}

impl Evaluation {
    pub(crate) const fn root_instance() -> ExpansionId {
        0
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
        let mut provenance = TextProvenance::new();
        provenance.push(0, text.len(), origin);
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

    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self {
            interpolations: IndexMap::new(),
            constructor_values: IndexMap::new(),
            expansions: IndexMap::new(),
            inline_expansions: IndexMap::new(),
        }
    }
}

pub(super) struct ExpansionPlanner<'a> {
    params: &'a IndexMap<String, InputValue>,
    bindings: &'a IndexMap<String, InputValue>,
    callables: &'a CallableCatalog,
    interpolations: IndexMap<(ExpansionId, SourceSpan), String>,
    constructor_values: IndexMap<(ExpansionId, SourceSpan), InputValue>,
    match_plans: MatchPlanCatalog,
    expansions: IndexMap<(ExpansionId, SourceSpan), Vec<ExpandedSyntaxNode>>,
    inline_expansions: IndexMap<(ExpansionId, SourceSpan), ExpandedInline>,
    next_instance: ExpansionId,
    expanded_blocks: usize,
    expansion_exhausted: bool,
    expansion_depth: usize,
    expression_engine: ExpressionEngine,
}

impl<'a> ExpansionPlanner<'a> {
    pub(super) fn new(
        params: &'a IndexMap<String, InputValue>,
        bindings: &'a IndexMap<String, InputValue>,
        callables: &'a CallableCatalog,
        expression_engine: ExpressionEngine,
        match_plans: MatchPlanCatalog,
    ) -> Self {
        Self {
            params,
            bindings,
            callables,
            interpolations: IndexMap::new(),
            constructor_values: IndexMap::new(),
            expansions: IndexMap::new(),
            inline_expansions: IndexMap::new(),
            next_instance: 1,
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
        }
    }

    fn next_instance(&mut self, origin: SourceSpan) -> Result<ExpansionId, Diagnostic> {
        let instance = self.next_instance;
        self.next_instance = self
            .next_instance
            .checked_add(1)
            .ok_or_else(|| Diagnostic::expansion_budget_exceeded(origin))?;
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
                if node.parent().is_some_and(|parent| {
                    parent.kind() == SyntaxKind::ArgumentList
                        && parent
                            .parent()
                            .is_none_or(|grand| grand.kind() != SyntaxKind::CallExpression)
                }) && let Some(argument) = syntax::CallArgument::cast(node.clone())
                    && let Some(expression) = argument.value()
                    && expression_references_runtime(&expression, self.bindings, locals)
                {
                    diagnostics.push(Diagnostic::unsupported_runtime_expression(
                        expression.origin(),
                    ));
                }
                return;
            }
            _ => {}
        }

        if context.accepts(node.clone())
            && !self.bump_expanded_block(SourceSpan::from_range(node.text_range()), diagnostics)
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

    fn visit_block_call(
        &mut self,
        call: syntax::BlockCall,
        instance: ExpansionId,
        locals: &mut Vec<(String, InputValue)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = call.origin();
        let Some(expression) = call.call() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed block component call has no call expression",
                origin,
            ));
            return;
        };
        let Some(callee) = expression.callee() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed block component call has no callee",
                origin,
            ));
            return;
        };
        let name = callee.text();
        let Some(component) = self.callables.component(name).cloned() else {
            let found = self
                .callables
                .function(name)
                .map_or("an unknown callable", |_| "a data function");
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                name,
                "a blocks component",
                found,
                origin,
            ));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        };
        if component.kind != syntax::ComponentKind::Blocks {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                name,
                "a blocks component",
                "an inline component",
                origin,
            ));
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        if let Err(error) = self.expression_engine.enter_call(origin) {
            diagnostics.push(error);
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let caller_environment = EvalEnvironment {
            params: self.params,
            bindings: self.bindings,
            locals,
            callables: Some(self.callables),
        };
        let arguments = match evaluate_call_arguments(
            name,
            &component.parameters,
            &expression,
            &caller_environment,
            &mut self.expression_engine,
        ) {
            Ok(arguments) => arguments,
            Err(error) => {
                diagnostics.push(error);
                self.expression_engine.leave_call();
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        if !self.enter_expansion(origin, diagnostics) {
            self.expression_engine.leave_call();
            self.expansions.insert((instance, origin), Vec::new());
            return;
        }
        let locals_before = locals.len();
        locals.extend(arguments);
        let child_instance = match self.next_instance(origin) {
            Ok(instance) => instance,
            Err(error) => {
                diagnostics.push(error);
                locals.truncate(locals_before);
                self.leave_expansion();
                self.expression_engine.leave_call();
                self.expansions.insert((instance, origin), Vec::new());
                return;
            }
        };
        let mut expanded = Vec::new();
        for block in component.blocks() {
            let node = block.syntax().clone();
            self.visit_node_in_context(
                node.clone(),
                ExpansionContext::Blocks,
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
        locals.truncate(locals_before);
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
        let Some(callee) = expression.callee() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed inline component call has no callee",
                origin,
            ));
            return;
        };
        let name = callee.text();
        let Some(component) = self.callables.component(name).cloned() else {
            diagnostics.push(Diagnostic::unknown_callable(name, origin));
            return;
        };
        if component.kind != syntax::ComponentKind::Inline {
            diagnostics.push(Diagnostic::callable_kind_mismatch(
                name,
                "an inline component",
                "a blocks component",
                origin,
            ));
            return;
        }
        if let Err(error) = self.expression_engine.enter_call(origin) {
            diagnostics.push(error);
            return;
        }
        let caller_environment = EvalEnvironment {
            params: self.params,
            bindings: self.bindings,
            locals,
            callables: Some(self.callables),
        };
        let arguments = match evaluate_call_arguments(
            name,
            &component.parameters,
            &expression,
            &caller_environment,
            &mut self.expression_engine,
        ) {
            Ok(arguments) => arguments,
            Err(error) => {
                diagnostics.push(error);
                self.expression_engine.leave_call();
                return;
            }
        };
        if !self.enter_expansion(origin, diagnostics) {
            self.expression_engine.leave_call();
            return;
        }
        let locals_before = locals.len();
        locals.extend(arguments);
        let child_instance = match self.next_instance(origin) {
            Ok(instance) => instance,
            Err(error) => {
                diagnostics.push(error);
                locals.truncate(locals_before);
                self.leave_expansion();
                self.expression_engine.leave_call();
                return;
            }
        };
        if let Some(sequence) = component.inline_body() {
            self.visit_node(
                sequence.syntax().clone(),
                child_instance,
                locals,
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
        locals.truncate(locals_before);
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
        let Some(condition) = block.condition() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed if block has no condition",
                block.origin(),
            ));
            return;
        };
        let selected = match self.evaluate(&condition, locals) {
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
                    condition.origin(),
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
        if !self.enter_expansion(block.origin(), diagnostics) {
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
        let Some(scrutinee) = block.scrutinee() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed match block has no scrutinee",
                block.origin(),
            ));
            return;
        };
        let value = match self.evaluate(&scrutinee, locals) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                self.expansions
                    .insert((instance, block.origin()), Vec::new());
                return;
            }
        };
        let Some(plan) = self.match_plans.get(block.origin()) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "validated match block has no typed plan",
                block.origin(),
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        let Some((selected, binding)) = plan.select(&value) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "validated exhaustive match block selected no arm",
                block.origin(),
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        let binding = binding.map(|(name, value)| (name.to_owned(), value.clone()));
        let Some(arm) = block.arms().nth(selected) else {
            diagnostics.push(Diagnostic::internal_invariant(
                "typed match block plan does not align with syntax arms",
                block.origin(),
            ));
            self.expansions
                .insert((instance, block.origin()), Vec::new());
            return;
        };
        if !self.enter_expansion(block.origin(), diagnostics) {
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
        let Some(binding) = block.binding() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed for block has no binding",
                block.origin(),
            ));
            return;
        };
        let Some(iterable) = block.iterable() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed for block has no iterable",
                block.origin(),
            ));
            return;
        };
        let items = match self.evaluate(&iterable, locals) {
            Ok(InputValue::List(items)) => items,
            Ok(value) => {
                diagnostics.push(Diagnostic::non_iterable_expression(
                    value.kind_name(),
                    iterable.origin(),
                ));
                Vec::new()
            }
            Err(error) => {
                diagnostics.push(error);
                Vec::new()
            }
        };
        if let Err(error) = self
            .expression_engine
            .consume_iterations(items.len(), iterable.origin())
        {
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
        if !self.enter_expansion(block.origin(), diagnostics) {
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
            let child_instance = match self.next_instance(block.origin()) {
                Ok(instance) => instance,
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
        let Some(expression) = interpolation.expression() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed value interpolation has no expression",
                interpolation.origin(),
            ));
            return;
        };
        if let Some(call) = expression.call()
            && call
                .callee()
                .is_some_and(|callee| self.callables.component(callee.text()).is_some())
        {
            self.visit_inline_call(interpolation, call, instance, locals, diagnostics);
            return;
        }
        match self.evaluate(&expression, locals) {
            Ok(value) => match value.canonical_text() {
                Some(text) => {
                    self.interpolations
                        .insert((instance, interpolation.origin()), text);
                }
                None => diagnostics.push(Diagnostic::invalid_interpolation_type(
                    value.kind_name(),
                    interpolation.origin(),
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
        let inside_content_control = node.ancestors().any(|ancestor| {
            ancestor.kind() == SyntaxKind::ContentControl
                || syntax::NamedArgument::cast(ancestor).is_some_and(|argument| {
                    argument.name().is_some_and(|name| name.text() == "sdt")
                })
        });
        let supported_boolean = inside_content_control
            && matches!(
                name.as_deref(),
                Some("checked" | "allow_insert_delete" | "multiline" | "temporary")
            );
        if !supported_boolean {
            if expression_references_runtime(&expression, self.bindings, locals) {
                diagnostics.push(Diagnostic::unsupported_runtime_expression(
                    expression.origin(),
                ));
            }
            return;
        }
        if expression_is_boolean_literal(&expression) {
            return;
        }
        match self.evaluate(&expression, locals) {
            Ok(value @ InputValue::Bool(_)) => {
                self.constructor_values
                    .insert((instance, expression.origin()), value);
            }
            Ok(value) => diagnostics.push(Diagnostic::invalid_expression_type(
                "constructor argument",
                "bool",
                value.kind_name(),
                expression.origin(),
            )),
            Err(error) => diagnostics.push(error),
        }
    }

    fn evaluate(
        &mut self,
        expression: &syntax::Expression,
        locals: &[(String, InputValue)],
    ) -> Result<InputValue, Diagnostic> {
        self.expression_engine.evaluate(
            expression,
            &EvalEnvironment {
                params: self.params,
                bindings: self.bindings,
                locals,
                callables: Some(self.callables),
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
