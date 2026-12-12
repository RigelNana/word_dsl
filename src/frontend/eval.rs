use std::cmp::Ordering;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
use crate::source::SourceSpan;
use crate::syntax::{self, SyntaxKind};

use super::InputType;
use super::callable::{CallableCatalog, CallableKey, CallableParameter};
use super::expression::{
    BinaryOperator, NameMember, NameRoot, TypedExprNode, TypedExprPlan, UnaryOperator,
    lower_expression,
};
use super::input::{InputValue, MAX_COLLECTION_ITEMS};
use super::type_catalog::TypeCatalog;

const MAX_FUNCTION_CALLS: usize = 100_000;
const MAX_CALL_DEPTH: usize = 128;

pub(super) struct EvalEnvironment<'a> {
    pub(super) params: &'a IndexMap<String, InputValue>,
    pub(super) bindings: &'a IndexMap<(ModuleId, String), InputValue>,
    pub(super) locals: &'a [(String, InputValue)],
    pub(super) callables: Option<&'a CallableCatalog>,
    pub(super) scope: &'a [ModuleId],
    pub(super) graph: &'a ModuleGraph,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct PlanCacheKey {
    source_module: ModuleId,
    parent_module: Option<ModuleId>,
    origin: SourceSpan,
}

struct PreparedFunctionCall<'a> {
    function: &'a super::callable::FunctionSpec,
    locals: Vec<(String, InputValue)>,
    plan: Rc<TypedExprPlan>,
}

pub(super) struct ExpressionEngine {
    plans: IndexMap<PlanCacheKey, Rc<TypedExprPlan>>,
    types: TypeCatalog,
    module_binding_types: IndexMap<(ModuleId, String), InputType>,
    calls: usize,
    call_depth: usize,
    collection_items: usize,
    iteration_steps: usize,
}

impl ExpressionEngine {
    pub(super) fn new(types: TypeCatalog) -> Self {
        Self {
            plans: IndexMap::new(),
            types,
            module_binding_types: IndexMap::new(),
            calls: 0,
            call_depth: 0,
            collection_items: 0,
            iteration_steps: 0,
        }
    }

    pub(super) fn set_module_binding_types(
        &mut self,
        binding_types: IndexMap<(ModuleId, String), InputType>,
    ) {
        self.module_binding_types = binding_types;
    }

    pub(super) fn insert_module_binding_type(
        &mut self,
        module: ModuleId,
        name: String,
        kind: InputType,
    ) {
        self.module_binding_types.insert((module, name), kind);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &mut self,
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        parameter_types: &IndexMap<String, InputType>,
        value_types: &IndexMap<String, InputType>,
        callables: Option<&CallableCatalog>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InputType> {
        self.prepare_with_expected(
            expression,
            scope,
            graph,
            parameter_types,
            value_types,
            callables,
            None,
            diagnostics,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_with_expected(
        &mut self,
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        parameter_types: &IndexMap<String, InputType>,
        value_types: &IndexMap<String, InputType>,
        callables: Option<&CallableCatalog>,
        expected: Option<&InputType>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InputType> {
        let source_module = scope.first().copied().unwrap_or(ModuleId::ROOT);
        let cache_key = PlanCacheKey {
            source_module,
            parent_module: scope.get(1).copied(),
            origin: expression.origin().with_file_id(source_module.raw()),
        };
        if let Some(plan) = self.plans.get(&cache_key) {
            return Some(plan.kind().clone());
        }
        let diagnostic_count = diagnostics.len();
        let plan = lower_expression(
            expression,
            scope,
            graph,
            parameter_types,
            value_types,
            &self.module_binding_types,
            &self.types,
            callables,
            expected,
            diagnostics,
        )?;
        if diagnostics.len() != diagnostic_count {
            return None;
        }
        let kind = plan.kind().clone();
        self.plans.insert(cache_key, Rc::new(plan));
        Some(kind)
    }

    pub(super) fn evaluate(
        &mut self,
        expression: &syntax::Expression,
        environment: &EvalEnvironment<'_>,
    ) -> Result<InputValue, Diagnostic> {
        self.evaluate_with_expected(expression, environment, None)
    }

    pub(super) fn evaluate_with_expected(
        &mut self,
        expression: &syntax::Expression,
        environment: &EvalEnvironment<'_>,
        expected: Option<&InputType>,
    ) -> Result<InputValue, Diagnostic> {
        self.evaluate_with_expected_and_local_types(expression, environment, expected, None)
    }

    fn evaluate_with_expected_and_local_types(
        &mut self,
        expression: &syntax::Expression,
        environment: &EvalEnvironment<'_>,
        expected: Option<&InputType>,
        declared_local_types: Option<&[CallableParameter]>,
    ) -> Result<InputValue, Diagnostic> {
        let plan = self.resolve_plan(expression, environment, expected, declared_local_types)?;
        self.evaluate_plan(&plan, environment, &mut Vec::new())
    }

    #[inline(never)]
    fn resolve_plan(
        &mut self,
        expression: &syntax::Expression,
        environment: &EvalEnvironment<'_>,
        expected: Option<&InputType>,
        declared_local_types: Option<&[CallableParameter]>,
    ) -> Result<Rc<TypedExprPlan>, Diagnostic> {
        let source_module = environment.scope.first().copied().unwrap_or(ModuleId::ROOT);
        let origin = expression.origin().with_file_id(source_module.raw());
        let cache_key = PlanCacheKey {
            source_module,
            parent_module: environment.scope.get(1).copied(),
            origin,
        };
        if !self.plans.contains_key(&cache_key) {
            self.prepare_missing_plan(
                expression,
                environment,
                expected,
                declared_local_types,
                source_module,
                origin,
            )?;
        }
        Ok(Rc::clone(
            self.plans
                .get(&cache_key)
                .expect("prepared expression plan must be cached"),
        ))
    }

    #[inline(never)]
    fn prepare_missing_plan(
        &mut self,
        expression: &syntax::Expression,
        environment: &EvalEnvironment<'_>,
        expected: Option<&InputType>,
        declared_local_types: Option<&[CallableParameter]>,
        source_module: ModuleId,
        origin: SourceSpan,
    ) -> Result<(), Diagnostic> {
        let parameter_types = environment
            .params
            .iter()
            .map(|(name, value)| (name.clone(), InputType::from_value(value)))
            .collect();
        let mut value_types = IndexMap::<String, InputType>::new();
        for &module_id in environment.scope.iter().rev() {
            if !self.module_binding_types.is_empty() {
                for ((owner, name), kind) in &self.module_binding_types {
                    if *owner == module_id {
                        value_types.insert(name.clone(), kind.clone());
                    }
                }
            } else {
                for ((owner, name), value) in environment.bindings {
                    if *owner == module_id {
                        value_types.insert(name.clone(), InputType::from_value(value));
                    }
                }
            }
        }
        if let Some(declared) = declared_local_types {
            for parameter in declared {
                value_types.insert(parameter.name.clone(), parameter.kind.clone());
            }
        } else {
            for (name, value) in environment.locals {
                value_types.insert(name.clone(), InputType::from_value(value));
            }
        }
        let mut diagnostics = Vec::new();
        if self
            .prepare_with_expected(
                expression,
                environment.scope,
                environment.graph,
                &parameter_types,
                &value_types,
                environment.callables,
                expected,
                &mut diagnostics,
            )
            .is_none()
        {
            return Err(diagnostics
                .into_iter()
                .next()
                .unwrap_or_else(|| {
                    Diagnostic::internal_invariant(
                        "expression lowering failed without a diagnostic",
                        origin,
                    )
                })
                .with_file_id_if_root(source_module.raw()));
        }
        Ok(())
    }

    pub(super) fn enter_call(&mut self, origin: SourceSpan) -> Result<(), Diagnostic> {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or_else(|| Diagnostic::callable_budget_exceeded(origin))?;
        if self.calls > MAX_FUNCTION_CALLS || self.call_depth >= MAX_CALL_DEPTH {
            return Err(Diagnostic::callable_budget_exceeded(origin));
        }
        self.call_depth += 1;
        Ok(())
    }

    pub(super) fn leave_call(&mut self) {
        self.call_depth -= 1;
    }

    pub(super) fn consume_iterations(
        &mut self,
        amount: usize,
        origin: SourceSpan,
    ) -> Result<(), Diagnostic> {
        self.iteration_steps = self
            .iteration_steps
            .checked_add(amount)
            .ok_or_else(|| Diagnostic::collection_budget_exceeded(origin))?;
        if self.iteration_steps > MAX_COLLECTION_ITEMS {
            Err(Diagnostic::collection_budget_exceeded(origin))
        } else {
            Ok(())
        }
    }

    fn consume_collection(&mut self, amount: usize, origin: SourceSpan) -> Result<(), Diagnostic> {
        self.collection_items = self
            .collection_items
            .checked_add(amount)
            .ok_or_else(|| Diagnostic::collection_budget_exceeded(origin))?;
        if self.collection_items > MAX_COLLECTION_ITEMS {
            Err(Diagnostic::collection_budget_exceeded(origin))
        } else {
            Ok(())
        }
    }

    fn evaluate_plan(
        &mut self,
        plan: &TypedExprPlan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        match plan.node() {
            TypedExprNode::Literal(value) => Ok(value.clone()),
            TypedExprNode::Name { root, members } => {
                Self::evaluate_name(root, members, environment, dynamic_locals)
            }
            TypedExprNode::List(items) => {
                self.evaluate_list(items, plan.origin(), environment, dynamic_locals)
            }
            TypedExprNode::Record(fields) => {
                self.evaluate_record(fields, environment, dynamic_locals)
            }
            TypedExprNode::InclusiveRange { start, end } => {
                self.evaluate_inclusive_range(*start, *end, plan.origin())
            }
            TypedExprNode::Conditional {
                condition,
                then_plan,
                else_plan,
            } => self.evaluate_conditional(
                condition,
                then_plan,
                else_plan,
                environment,
                dynamic_locals,
            ),
            TypedExprNode::Match {
                scrutinee,
                match_plan,
                arms,
            } => self.evaluate_match(
                scrutinee,
                match_plan,
                arms,
                plan.origin(),
                environment,
                dynamic_locals,
            ),
            TypedExprNode::Unary {
                operator,
                operator_origin,
                operand,
            } => self.evaluate_unary(
                *operator,
                *operator_origin,
                operand,
                environment,
                dynamic_locals,
            ),
            TypedExprNode::Binary {
                operator,
                operator_origin,
                left,
                right,
            } => self.evaluate_binary(
                *operator,
                *operator_origin,
                left,
                right,
                environment,
                dynamic_locals,
            ),
            TypedExprNode::FunctionCall { key, arguments } => self.evaluate_function_call(
                key,
                arguments,
                plan.origin(),
                environment,
                dynamic_locals,
            ),
            TypedExprNode::ListComprehension {
                binding,
                iterable,
                filter,
                element,
            } => self.evaluate_list_comprehension(
                binding,
                iterable,
                filter.as_deref(),
                element,
                plan.origin(),
                environment,
                dynamic_locals,
            ),
        }
    }

    #[inline(never)]
    fn evaluate_list(
        &mut self,
        items: &[TypedExprPlan],
        origin: SourceSpan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        self.consume_collection(items.len(), origin)?;
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(self.evaluate_plan(item, environment, dynamic_locals)?);
        }
        Ok(InputValue::List(values))
    }

    #[inline(never)]
    fn evaluate_record(
        &mut self,
        fields: &[(String, TypedExprPlan)],
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let mut values = Vec::with_capacity(fields.len());
        for (name, field) in fields {
            values.push((
                name.clone(),
                self.evaluate_plan(field, environment, dynamic_locals)?,
            ));
        }
        Ok(InputValue::Record(values))
    }

    #[inline(never)]
    fn evaluate_inclusive_range(
        &mut self,
        start: i64,
        end: i64,
        origin: SourceSpan,
    ) -> Result<InputValue, Diagnostic> {
        let length = if start > end {
            0
        } else {
            let length = i128::from(end) - i128::from(start) + 1;
            usize::try_from(length).map_err(|_| Diagnostic::collection_budget_exceeded(origin))?
        };
        self.consume_collection(length, origin)?;
        let mut values = Vec::with_capacity(length);
        if start <= end {
            for value in start..=end {
                values.push(InputValue::Int(value));
            }
        }
        Ok(InputValue::List(values))
    }

    #[inline(never)]
    fn evaluate_conditional(
        &mut self,
        condition: &TypedExprPlan,
        then_plan: &TypedExprPlan,
        else_plan: &TypedExprPlan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        match self.evaluate_plan(condition, environment, dynamic_locals)? {
            InputValue::Bool(true) => self.evaluate_plan(then_plan, environment, dynamic_locals),
            InputValue::Bool(false) => self.evaluate_plan(else_plan, environment, dynamic_locals),
            found => Err(Diagnostic::non_boolean_condition(
                found.kind_name(),
                condition.origin(),
            )),
        }
    }

    #[inline(never)]
    fn evaluate_match(
        &mut self,
        scrutinee: &TypedExprPlan,
        match_plan: &super::match_plan::ResolvedMatchPlan,
        arms: &[TypedExprPlan],
        origin: SourceSpan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let value = self.evaluate_plan(scrutinee, environment, dynamic_locals)?;
        let Some((selected, binding)) = match_plan.select(&value) else {
            return Err(Diagnostic::internal_invariant(
                "validated exhaustive match selected no arm",
                origin,
            ));
        };
        if let Some((name, value)) = binding {
            dynamic_locals.push((name.to_owned(), value.clone()));
            let result = self.evaluate_plan(&arms[selected], environment, dynamic_locals);
            dynamic_locals.pop();
            result
        } else {
            self.evaluate_plan(&arms[selected], environment, dynamic_locals)
        }
    }

    #[inline(never)]
    fn evaluate_unary(
        &mut self,
        operator: UnaryOperator,
        operator_origin: SourceSpan,
        operand: &TypedExprPlan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let value = self.evaluate_plan(operand, environment, dynamic_locals)?;
        Self::apply_unary(operator, operator_origin, value)
    }

    #[inline(never)]
    fn evaluate_binary(
        &mut self,
        operator: BinaryOperator,
        operator_origin: SourceSpan,
        left: &TypedExprPlan,
        right: &TypedExprPlan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let left = self.evaluate_plan(left, environment, dynamic_locals)?;
        if operator == BinaryOperator::Coalesce {
            return match left {
                InputValue::Option(Some(value)) => Ok(*value),
                InputValue::Option(None) => self.evaluate_plan(right, environment, dynamic_locals),
                found => Err(Diagnostic::invalid_expression_type(
                    "??",
                    "an option on the left",
                    found.kind_name(),
                    operator_origin,
                )),
            };
        }
        let right = self.evaluate_plan(right, environment, dynamic_locals)?;
        Self::apply_binary(left, operator, operator_origin, right)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn evaluate_list_comprehension(
        &mut self,
        binding: &str,
        iterable: &TypedExprPlan,
        filter: Option<&TypedExprPlan>,
        element: &TypedExprPlan,
        origin: SourceSpan,
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let iterable = self.evaluate_plan(iterable, environment, dynamic_locals)?;
        let InputValue::List(items) = iterable else {
            return Err(Diagnostic::non_iterable_expression(
                iterable.kind_name(),
                origin,
            ));
        };
        self.consume_iterations(items.len(), origin)?;
        let mut values = Vec::new();
        for item in items {
            dynamic_locals.push((binding.to_owned(), item));
            let result = (|| {
                if let Some(filter) = filter {
                    match self.evaluate_plan(filter, environment, dynamic_locals)? {
                        InputValue::Bool(true) => {}
                        InputValue::Bool(false) => return Ok(None),
                        found => {
                            return Err(Diagnostic::non_boolean_condition(
                                found.kind_name(),
                                filter.origin(),
                            ));
                        }
                    }
                }
                self.consume_collection(1, origin)?;
                self.evaluate_plan(element, environment, dynamic_locals)
                    .map(Some)
            })();
            dynamic_locals.pop();
            if let Some(value) = result? {
                values.push(value);
            }
        }
        Ok(InputValue::List(values))
    }

    #[inline(never)]
    fn lookup_function<'a>(
        catalog: Option<&'a CallableCatalog>,
        key: &CallableKey,
        origin: SourceSpan,
    ) -> Result<&'a super::callable::FunctionSpec, Diagnostic> {
        let Some(catalog) = catalog else {
            return Err(Diagnostic::unknown_callable(&key.name, origin));
        };
        if let Some(function) = catalog.function(key) {
            return Ok(function);
        }
        let found =
            catalog
                .component(key)
                .map_or("an unknown callable", |component| match component.kind {
                    syntax::ComponentKind::Blocks => "a blocks component",
                    syntax::ComponentKind::Inline => "an inline component",
                });
        Err(Diagnostic::callable_kind_mismatch(
            &key.name,
            "a data function",
            found,
            origin,
        ))
    }

    #[inline(never)]
    fn bind_function_arguments(
        &mut self,
        function: &super::callable::FunctionSpec,
        arguments: &[Option<TypedExprPlan>],
        origin: SourceSpan,
        owner_scope: &[ModuleId],
        caller_environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<Vec<(String, InputValue)>, Diagnostic> {
        let mut locals = Vec::with_capacity(function.parameters.len());
        for (index, (parameter, argument)) in function.parameters.iter().zip(arguments).enumerate()
        {
            let value_origin = argument
                .as_ref()
                .map_or(parameter.origin, TypedExprPlan::origin);
            let value = if let Some(argument) = argument {
                self.evaluate_plan(argument, caller_environment, dynamic_locals)?
            } else {
                let Some(default) = parameter.default.as_ref() else {
                    return Err(Diagnostic::missing_callable_argument(
                        &function.name,
                        &parameter.name,
                        origin,
                    ));
                };
                let default_environment = EvalEnvironment {
                    params: caller_environment.params,
                    bindings: caller_environment.bindings,
                    locals: &locals,
                    callables: caller_environment.callables,
                    scope: owner_scope,
                    graph: caller_environment.graph,
                };
                self.evaluate_with_expected_and_local_types(
                    default,
                    &default_environment,
                    Some(&parameter.kind),
                    Some(&function.parameters[..index]),
                )?
            };
            if !parameter.kind.accepts(&value) {
                return Err(Diagnostic::callable_argument_type_mismatch(
                    &function.name,
                    &parameter.name,
                    &parameter.kind.name(),
                    value.kind_name(),
                    value_origin,
                ));
            }
            locals.push((parameter.name.clone(), value));
        }
        Ok(locals)
    }

    #[inline(never)]
    fn verify_function_return(
        function: &super::callable::FunctionSpec,
        value: InputValue,
    ) -> Result<InputValue, Diagnostic> {
        if !function.return_type.accepts(&value) {
            return Err(Diagnostic::callable_return_type_mismatch(
                &function.name,
                &function.return_type.name(),
                value.kind_name(),
                function.body.origin().with_file_id(function.owner.raw()),
            ));
        }
        Ok(value)
    }

    #[inline(never)]
    fn prepare_function_call<'a>(
        &mut self,
        key: &CallableKey,
        arguments: &[Option<TypedExprPlan>],
        origin: SourceSpan,
        caller_environment: &EvalEnvironment<'a>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<PreparedFunctionCall<'a>, Diagnostic> {
        let function = Self::lookup_function(caller_environment.callables, key, origin)?;
        self.enter_call(origin)?;
        let owner_scope = [function.owner];
        let locals = if function.parameters.is_empty() {
            Vec::new()
        } else {
            match self.bind_function_arguments(
                function,
                arguments,
                origin,
                &owner_scope,
                caller_environment,
                dynamic_locals,
            ) {
                Ok(locals) => locals,
                Err(error) => {
                    self.leave_call();
                    return Err(error);
                }
            }
        };
        let function_environment = EvalEnvironment {
            params: caller_environment.params,
            bindings: caller_environment.bindings,
            locals: &locals,
            callables: caller_environment.callables,
            scope: &owner_scope,
            graph: caller_environment.graph,
        };
        let plan = match self.resolve_plan(
            &function.body,
            &function_environment,
            Some(&function.return_type),
            Some(&function.parameters),
        ) {
            Ok(plan) => plan,
            Err(error) => {
                self.leave_call();
                return Err(error);
            }
        };
        Ok(PreparedFunctionCall {
            function,
            locals,
            plan,
        })
    }

    #[inline(never)]
    fn evaluate_function_call(
        &mut self,
        key: &CallableKey,
        arguments: &[Option<TypedExprPlan>],
        origin: SourceSpan,
        caller_environment: &EvalEnvironment<'_>,
        dynamic_locals: &mut Vec<(String, InputValue)>,
    ) -> Result<InputValue, Diagnostic> {
        let PreparedFunctionCall {
            function,
            locals,
            plan,
        } =
            self.prepare_function_call(key, arguments, origin, caller_environment, dynamic_locals)?;
        let owner_scope = [function.owner];
        let function_environment = EvalEnvironment {
            params: caller_environment.params,
            bindings: caller_environment.bindings,
            locals: &locals,
            callables: caller_environment.callables,
            scope: &owner_scope,
            graph: caller_environment.graph,
        };
        let mut body_locals = Vec::new();
        let result = self.evaluate_plan(&plan, &function_environment, &mut body_locals);
        self.leave_call();
        Self::verify_function_return(function, result?)
    }

    pub(super) fn evaluate_call_arguments(
        &mut self,
        callable: &str,
        owner: ModuleId,
        parameters: &[CallableParameter],
        call: &syntax::CallExpression,
        caller_environment: &EvalEnvironment<'_>,
    ) -> Result<Vec<(String, InputValue)>, Diagnostic> {
        let caller_file_id = caller_environment
            .scope
            .first()
            .copied()
            .unwrap_or(ModuleId::ROOT)
            .raw();
        let mut diagnostics = Vec::new();
        let expressions =
            CallableCatalog::validate_argument_shape(callable, parameters, call, &mut diagnostics);
        if let Some(error) = diagnostics.into_iter().next() {
            return Err(error.with_file_id_if_root(caller_file_id));
        }
        let owner_scope = [owner];
        let mut values = Vec::with_capacity(parameters.len());
        for (index, (parameter, expression)) in parameters.iter().zip(expressions).enumerate() {
            let value_origin = expression.as_ref().map_or(parameter.origin, |expr| {
                expr.origin().with_file_id(caller_file_id)
            });
            let value = if let Some(expression) = expression {
                self.evaluate_with_expected(&expression, caller_environment, Some(&parameter.kind))?
            } else {
                let Some(default) = parameter.default.as_ref() else {
                    return Err(Diagnostic::missing_callable_argument(
                        callable,
                        &parameter.name,
                        call.origin().with_file_id(caller_file_id),
                    ));
                };
                let default_environment = EvalEnvironment {
                    params: caller_environment.params,
                    bindings: caller_environment.bindings,
                    locals: &values,
                    callables: caller_environment.callables,
                    scope: &owner_scope,
                    graph: caller_environment.graph,
                };
                self.evaluate_with_expected_and_local_types(
                    default,
                    &default_environment,
                    Some(&parameter.kind),
                    Some(&parameters[..index]),
                )?
            };
            if !parameter.kind.accepts(&value) {
                return Err(Diagnostic::callable_argument_type_mismatch(
                    callable,
                    &parameter.name,
                    &parameter.kind.name(),
                    value.kind_name(),
                    value_origin,
                ));
            }
            values.push((parameter.name.clone(), value));
        }
        Ok(values)
    }

    pub(super) fn expression_has_name_reference(
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        types: &TypeCatalog,
    ) -> bool {
        Self::expression_has_free_name(expression, &mut Vec::new(), scope, graph, types)
    }

    fn expression_has_free_name(
        expression: &syntax::Expression,
        locals: &mut Vec<String>,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        types: &TypeCatalog,
    ) -> bool {
        if let Some(if_expression) = expression.if_expression() {
            return if_expression.expressions().any(|branch| {
                Self::expression_has_free_name(&branch, locals, scope, graph, types)
            });
        }
        if let Some(match_expression) = expression.match_expression() {
            if match_expression.scrutinee().is_none_or(|scrutinee| {
                Self::expression_has_free_name(&scrutinee, locals, scope, graph, types)
            }) {
                return true;
            }
            for arm in match_expression.arms() {
                let binding = arm.pattern().and_then(|pattern| {
                    if pattern.dot_variant().is_some() || pattern.qualified_segments().is_some() {
                        return None;
                    }
                    let identifiers = pattern.identifiers();
                    (identifiers.len() == 1).then(|| identifiers[0].text().to_owned())
                });
                if let Some(binding) = &binding {
                    locals.push(binding.clone());
                }
                let found = arm.value().is_none_or(|value| {
                    Self::expression_has_free_name(&value, locals, scope, graph, types)
                });
                if binding.is_some() {
                    locals.pop();
                }
                if found {
                    return true;
                }
            }
            return false;
        }
        if let Some(list) = expression.list() {
            if let Some(comprehension) = list.comprehension() {
                if comprehension.iterable().is_some_and(|iterable| {
                    Self::expression_has_free_name(&iterable, locals, scope, graph, types)
                }) {
                    return true;
                }
                let Some(binding) = comprehension.binding() else {
                    return true;
                };
                locals.push(binding.text().to_owned());
                let found = comprehension.element().is_some_and(|element| {
                    Self::expression_has_free_name(&element, locals, scope, graph, types)
                }) || comprehension.filter().is_some_and(|filter| {
                    Self::expression_has_free_name(&filter, locals, scope, graph, types)
                });
                locals.pop();
                return found;
            }
            return list
                .items()
                .any(|item| Self::expression_has_free_name(&item, locals, scope, graph, types));
        }
        if let Some(record) = expression.record() {
            return record.arguments().any(|argument| {
                argument.value().is_none_or(|value| {
                    Self::expression_has_free_name(&value, locals, scope, graph, types)
                })
            });
        }
        if expression.integer_range().is_some() {
            return false;
        }
        let tokens = expression.tokens().collect::<Vec<_>>();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind() != SyntaxKind::Identifier {
                continue;
            }
            let previous_is_access = index > 0
                && matches!(
                    tokens[index - 1].kind(),
                    SyntaxKind::Dot | SyntaxKind::OptionalDot
                );
            let local_enum_constructor = tokens
                .get(index + 1)
                .is_some_and(|next| next.kind() == SyntaxKind::Dot)
                && types.resolve_local_enum(scope, token.text()).is_some();
            let qualified_enum_constructor = tokens
                .get(index + 1)
                .is_some_and(|next| next.kind() == SyntaxKind::Dot)
                && tokens
                    .get(index + 2)
                    .is_some_and(|next| next.kind() == SyntaxKind::Identifier)
                && tokens
                    .get(index + 3)
                    .is_some_and(|next| next.kind() == SyntaxKind::Dot)
                && types
                    .resolve_qualified_enum(scope, graph, token.text(), tokens[index + 2].text())
                    .is_some();
            if !previous_is_access
                && !local_enum_constructor
                && !qualified_enum_constructor
                && !matches!(token.text(), "true" | "false")
                && !locals.iter().rev().any(|name| name == token.text())
            {
                return true;
            }
        }
        false
    }

    pub(super) fn expression_is_boolean_literal(expression: &syntax::Expression) -> bool {
        let mut tokens = expression.tokens();
        let result = tokens.next().is_some_and(|token| {
            token.kind() == SyntaxKind::Identifier && matches!(token.text(), "true" | "false")
        });
        result && tokens.next().is_none()
    }

    pub(super) fn expression_references_runtime(
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        bindings: &IndexMap<(ModuleId, String), InputValue>,
        locals: &[(String, InputValue)],
    ) -> bool {
        Self::expression_references_runtime_with(
            expression,
            scope,
            graph,
            bindings,
            locals,
            &mut Vec::new(),
        )
    }

    fn expression_references_runtime_with(
        expression: &syntax::Expression,
        scope: &[ModuleId],
        graph: &ModuleGraph,
        bindings: &IndexMap<(ModuleId, String), InputValue>,
        runtime_locals: &[(String, InputValue)],
        lexical_locals: &mut Vec<String>,
    ) -> bool {
        if let Some(if_expression) = expression.if_expression() {
            return if_expression.expressions().any(|branch| {
                Self::expression_references_runtime_with(
                    &branch,
                    scope,
                    graph,
                    bindings,
                    runtime_locals,
                    lexical_locals,
                )
            });
        }
        if let Some(match_expression) = expression.match_expression() {
            if match_expression.scrutinee().is_none_or(|scrutinee| {
                Self::expression_references_runtime_with(
                    &scrutinee,
                    scope,
                    graph,
                    bindings,
                    runtime_locals,
                    lexical_locals,
                )
            }) {
                return true;
            }
            for arm in match_expression.arms() {
                let binding = arm.pattern().and_then(|pattern| {
                    if pattern.dot_variant().is_some() || pattern.qualified_segments().is_some() {
                        return None;
                    }
                    let identifiers = pattern.identifiers();
                    (identifiers.len() == 1).then(|| identifiers[0].text().to_owned())
                });
                if let Some(binding) = &binding {
                    lexical_locals.push(binding.clone());
                }
                let found = arm.value().is_none_or(|value| {
                    Self::expression_references_runtime_with(
                        &value,
                        scope,
                        graph,
                        bindings,
                        runtime_locals,
                        lexical_locals,
                    )
                });
                if binding.is_some() {
                    lexical_locals.pop();
                }
                if found {
                    return true;
                }
            }
            return false;
        }
        if let Some(list) = expression.list() {
            if let Some(comprehension) = list.comprehension() {
                if comprehension.iterable().is_some_and(|iterable| {
                    Self::expression_references_runtime_with(
                        &iterable,
                        scope,
                        graph,
                        bindings,
                        runtime_locals,
                        lexical_locals,
                    )
                }) {
                    return true;
                }
                let Some(binding) = comprehension.binding() else {
                    return true;
                };
                lexical_locals.push(binding.text().to_owned());
                let found = comprehension.element().is_some_and(|element| {
                    Self::expression_references_runtime_with(
                        &element,
                        scope,
                        graph,
                        bindings,
                        runtime_locals,
                        lexical_locals,
                    )
                }) || comprehension.filter().is_some_and(|filter| {
                    Self::expression_references_runtime_with(
                        &filter,
                        scope,
                        graph,
                        bindings,
                        runtime_locals,
                        lexical_locals,
                    )
                });
                lexical_locals.pop();
                return found;
            }
            return list.items().any(|item| {
                Self::expression_references_runtime_with(
                    &item,
                    scope,
                    graph,
                    bindings,
                    runtime_locals,
                    lexical_locals,
                )
            });
        }
        if let Some(record) = expression.record() {
            return record.arguments().any(|argument| {
                argument.value().is_none_or(|value| {
                    Self::expression_references_runtime_with(
                        &value,
                        scope,
                        graph,
                        bindings,
                        runtime_locals,
                        lexical_locals,
                    )
                })
            });
        }
        if expression.integer_range().is_some() {
            return false;
        }
        if expression.calls().next().is_some() {
            return true;
        }
        let tokens = expression.tokens().collect::<Vec<_>>();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind() != SyntaxKind::Identifier {
                continue;
            }
            let previous_is_access = index > 0
                && matches!(
                    tokens[index - 1].kind(),
                    SyntaxKind::Dot | SyntaxKind::OptionalDot
                );
            if previous_is_access || lexical_locals.iter().rev().any(|name| name == token.text()) {
                continue;
            }
            if token.text() == "params"
                || runtime_locals
                    .iter()
                    .rev()
                    .any(|(name, _)| name == token.text())
                || scope
                    .iter()
                    .any(|&mod_id| bindings.contains_key(&(mod_id, token.text().to_owned())))
            {
                return true;
            }
            if let Some(target_mod) = graph.resolve_alias_in_scope(scope, token.text())
                && tokens
                    .get(index + 1)
                    .is_some_and(|next| next.kind() == SyntaxKind::Dot)
                && let Some(member) = tokens.get(index + 2)
                && member.kind() == SyntaxKind::Identifier
                && bindings.contains_key(&(target_mod, member.text().to_owned()))
            {
                return true;
            }
        }
        false
    }

    fn evaluate_name(
        root: &NameRoot,
        members: &[NameMember],
        environment: &EvalEnvironment<'_>,
        dynamic_locals: &[(String, InputValue)],
    ) -> Result<InputValue, Diagnostic> {
        let mut value = match root {
            NameRoot::Params(name) => environment
                .params
                .get(name)
                .ok_or_else(|| Diagnostic::unknown_member(name, SourceSpan::empty(0)))?
                .clone(),
            NameRoot::Value(name) => dynamic_locals
                .iter()
                .rev()
                .find(|(found, _)| found == name)
                .map(|(_, value)| value)
                .or_else(|| {
                    environment
                        .locals
                        .iter()
                        .rev()
                        .find(|(found, _)| found == name)
                        .map(|(_, value)| value)
                })
                .or_else(|| {
                    environment
                        .scope
                        .iter()
                        .find_map(|&module_id| environment.bindings.get(&(module_id, name.clone())))
                })
                .ok_or_else(|| Diagnostic::undefined_name(name, SourceSpan::empty(0)))?
                .clone(),
            NameRoot::ModuleBinding(target_mod, name) => environment
                .bindings
                .get(&(*target_mod, name.clone()))
                .ok_or_else(|| Diagnostic::unknown_member(name, SourceSpan::empty(0)))?
                .clone(),
        };
        for member in members {
            value = if member.optional {
                match value {
                    InputValue::Option(None) => InputValue::Option(None),
                    InputValue::Option(Some(value)) => match *value {
                        InputValue::Record(fields) => {
                            let field = fields
                                .into_iter()
                                .find(|(name, _)| name == &member.name)
                                .map(|(_, value)| value)
                                .ok_or_else(|| {
                                    Diagnostic::unknown_member(&member.name, member.origin)
                                })?;
                            match field {
                                field @ InputValue::Option(_) => field,
                                field => InputValue::Option(Some(Box::new(field))),
                            }
                        }
                        found => {
                            return Err(Diagnostic::invalid_expression_type(
                                "?.",
                                "an option containing a record",
                                found.kind_name(),
                                member.origin,
                            ));
                        }
                    },
                    found => {
                        return Err(Diagnostic::invalid_expression_type(
                            "?.",
                            "an option value",
                            found.kind_name(),
                            member.origin,
                        ));
                    }
                }
            } else {
                match value {
                    InputValue::Record(fields) => fields
                        .into_iter()
                        .find(|(name, _)| name == &member.name)
                        .map(|(_, value)| value)
                        .ok_or_else(|| Diagnostic::unknown_member(&member.name, member.origin))?,
                    found => {
                        return Err(Diagnostic::invalid_expression_type(
                            ".",
                            "a record value",
                            found.kind_name(),
                            member.origin,
                        ));
                    }
                }
            };
        }
        Ok(value)
    }

    fn apply_unary(
        operator: UnaryOperator,
        origin: SourceSpan,
        value: InputValue,
    ) -> Result<InputValue, Diagnostic> {
        match (operator, value) {
            (UnaryOperator::Not, InputValue::Bool(value)) => Ok(InputValue::Bool(!value)),
            (UnaryOperator::Negate, InputValue::Int(value)) => value
                .checked_neg()
                .map(InputValue::Int)
                .ok_or_else(|| Diagnostic::expression_overflow(origin)),
            (UnaryOperator::Negate, InputValue::Decimal(value)) => value
                .checked_neg()
                .map(InputValue::Decimal)
                .ok_or_else(|| Diagnostic::expression_overflow(origin)),
            (UnaryOperator::Not, found) => Err(Diagnostic::invalid_expression_type(
                "!",
                "bool",
                found.kind_name(),
                origin,
            )),
            (UnaryOperator::Negate, found) => Err(Diagnostic::invalid_expression_type(
                "-",
                "int or decimal",
                found.kind_name(),
                origin,
            )),
        }
    }

    fn apply_binary(
        left: InputValue,
        operator: BinaryOperator,
        origin: SourceSpan,
        right: InputValue,
    ) -> Result<InputValue, Diagnostic> {
        let found = format!("{} and {}", left.kind_name(), right.kind_name());
        match operator {
            BinaryOperator::Add => match (left, right) {
                (InputValue::String(mut left), InputValue::String(right)) => {
                    left.push_str(&right);
                    Ok(InputValue::String(left))
                }
                (InputValue::Int(left), InputValue::Int(right)) => left
                    .checked_add(right)
                    .map(InputValue::Int)
                    .ok_or_else(|| Diagnostic::expression_overflow(origin)),
                (InputValue::Decimal(left), InputValue::Decimal(right)) => left
                    .checked_add(&right)
                    .map(InputValue::Decimal)
                    .ok_or_else(|| Diagnostic::expression_overflow(origin)),
                _ => Err(Diagnostic::invalid_expression_type(
                    "+",
                    "two strings, two ints, or two decimals",
                    &found,
                    origin,
                )),
            },
            BinaryOperator::Multiply => match (left, right) {
                (InputValue::Int(left), InputValue::Int(right)) => left
                    .checked_mul(right)
                    .map(InputValue::Int)
                    .ok_or_else(|| Diagnostic::expression_overflow(origin)),
                (InputValue::Decimal(left), InputValue::Decimal(right)) => left
                    .checked_mul(&right)
                    .map(InputValue::Decimal)
                    .ok_or_else(|| Diagnostic::expression_overflow(origin)),
                (InputValue::Int(left), InputValue::Decimal(right))
                | (InputValue::Decimal(right), InputValue::Int(left)) => right
                    .checked_mul_int(left)
                    .map(InputValue::Decimal)
                    .ok_or_else(|| Diagnostic::expression_overflow(origin)),
                _ => Err(Diagnostic::invalid_expression_type(
                    "*",
                    "two ints, two decimals, or one int and one decimal",
                    &found,
                    origin,
                )),
            },
            BinaryOperator::And | BinaryOperator::Or => match (left, right) {
                (InputValue::Bool(left), InputValue::Bool(right)) => {
                    Ok(InputValue::Bool(if operator == BinaryOperator::And {
                        left && right
                    } else {
                        left || right
                    }))
                }
                _ => Err(Diagnostic::invalid_expression_type(
                    operator.text(),
                    "two bool values",
                    &found,
                    origin,
                )),
            },
            BinaryOperator::Equal | BinaryOperator::NotEqual => {
                let equal = match (&left, &right) {
                    (InputValue::String(left), InputValue::String(right)) => left == right,
                    (InputValue::Bool(left), InputValue::Bool(right)) => left == right,
                    (InputValue::Int(left), InputValue::Int(right)) => left == right,
                    (InputValue::Decimal(left), InputValue::Decimal(right)) => {
                        left.checked_cmp(right)
                            .ok_or_else(|| Diagnostic::expression_overflow(origin))?
                            == Ordering::Equal
                    }
                    (InputValue::Enum(left), InputValue::Enum(right))
                        if left.key() == right.key() =>
                    {
                        left.variant() == right.variant()
                    }
                    _ => {
                        return Err(Diagnostic::invalid_expression_type(
                            operator.text(),
                            "two values of the same type",
                            &found,
                            origin,
                        ));
                    }
                };
                Ok(InputValue::Bool(if operator == BinaryOperator::Equal {
                    equal
                } else {
                    !equal
                }))
            }
            BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual => {
                let ordering = match (&left, &right) {
                    (InputValue::String(left), InputValue::String(right)) => left.cmp(right),
                    (InputValue::Int(left), InputValue::Int(right)) => left.cmp(right),
                    (InputValue::Decimal(left), InputValue::Decimal(right)) => left
                        .checked_cmp(right)
                        .ok_or_else(|| Diagnostic::expression_overflow(origin))?,
                    _ => {
                        return Err(Diagnostic::invalid_expression_type(
                            operator.text(),
                            "two strings, two ints, or two decimals",
                            &found,
                            origin,
                        ));
                    }
                };
                let value = match operator {
                    BinaryOperator::Less => ordering == Ordering::Less,
                    BinaryOperator::LessEqual => ordering != Ordering::Greater,
                    BinaryOperator::Greater => ordering == Ordering::Greater,
                    BinaryOperator::GreaterEqual => ordering != Ordering::Less,
                    _ => unreachable!(),
                };
                Ok(InputValue::Bool(value))
            }
            BinaryOperator::Coalesce => unreachable!("coalesce is evaluated with short-circuiting"),
        }
    }
}

impl BinaryOperator {
    const fn text(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Multiply => "*",
            Self::And => "&&",
            Self::Or => "||",
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::Less => "<",
            Self::LessEqual => "<=",
            Self::Greater => ">",
            Self::GreaterEqual => ">=",
            Self::Coalesce => "??",
        }
    }
}
