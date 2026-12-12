use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::module::{ModuleGraph, ModuleId};
use crate::source::SourceSpan;
use crate::syntax::{self, SyntaxKind};

use super::InputType;
use super::callable::{CallableCatalog, CallableKey, CallableSpecRef};
use super::input::{DecimalValue, EnumValue, InputValue};
use super::match_plan::ResolvedMatchPlan;
use super::type_catalog::{EnumKey, TypeCatalog};

const MAX_EXPRESSION_NODES: usize = 512;

#[derive(Clone, Debug)]
pub(super) struct TypedExprPlan {
    kind: InputType,
    origin: SourceSpan,
    node: TypedExprNode,
}

impl TypedExprPlan {
    pub(super) const fn kind(&self) -> &InputType {
        &self.kind
    }

    pub(super) const fn origin(&self) -> SourceSpan {
        self.origin
    }

    pub(super) const fn node(&self) -> &TypedExprNode {
        &self.node
    }
}

#[derive(Clone, Debug)]
pub(super) enum TypedExprNode {
    Literal(InputValue),
    Name {
        root: NameRoot,
        members: Vec<NameMember>,
    },
    List(Vec<TypedExprPlan>),
    Record(Vec<(String, TypedExprPlan)>),
    InclusiveRange {
        start: i64,
        end: i64,
    },
    Conditional {
        condition: Box<TypedExprPlan>,
        then_plan: Box<TypedExprPlan>,
        else_plan: Box<TypedExprPlan>,
    },
    Match {
        scrutinee: Box<TypedExprPlan>,
        match_plan: ResolvedMatchPlan,
        arms: Vec<TypedExprPlan>,
    },
    Unary {
        operator: UnaryOperator,
        operator_origin: SourceSpan,
        operand: Box<TypedExprPlan>,
    },
    Binary {
        operator: BinaryOperator,
        operator_origin: SourceSpan,
        left: Box<TypedExprPlan>,
        right: Box<TypedExprPlan>,
    },
    FunctionCall {
        key: CallableKey,
        arguments: Vec<Option<TypedExprPlan>>,
    },
    ListComprehension {
        binding: String,
        iterable: Box<TypedExprPlan>,
        filter: Option<Box<TypedExprPlan>>,
        element: Box<TypedExprPlan>,
    },
}

#[derive(Clone, Debug)]
pub(super) enum NameRoot {
    Params(String),
    Value(String),
    ModuleBinding(ModuleId, String),
}

#[derive(Clone, Debug)]
pub(super) struct NameMember {
    pub(super) name: String,
    pub(super) optional: bool,
    pub(super) origin: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum UnaryOperator {
    Not,
    Negate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BinaryOperator {
    Add,
    Multiply,
    And,
    Or,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Coalesce,
}

#[derive(Clone)]
struct PlanToken {
    kind: SyntaxKind,
    text: String,
    origin: SourceSpan,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_expression(
    expression: &syntax::Expression,
    scope: &[ModuleId],
    graph: &ModuleGraph,
    parameters: &IndexMap<String, InputType>,
    values: &IndexMap<String, InputType>,
    module_bindings: &IndexMap<(ModuleId, String), InputType>,
    types: &TypeCatalog,
    catalog: Option<&CallableCatalog>,
    expected: Option<&InputType>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<TypedExprPlan> {
    let file_id = scope.first().copied().unwrap_or(ModuleId::ROOT).raw();
    if let Some(if_expression) = expression.if_expression() {
        let branches = if_expression.expressions().collect::<Vec<_>>();
        if branches.len() != 3 {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed conditional expression must contain three expressions",
                if_expression.origin().with_file_id(file_id),
            ));
            return None;
        }
        let condition = lower_expression(
            &branches[0],
            scope,
            graph,
            parameters,
            values,
            module_bindings,
            types,
            catalog,
            Some(&InputType::Bool),
            diagnostics,
        )?;
        if !type_compatible(&InputType::Bool, condition.kind()) {
            diagnostics.push(Diagnostic::non_boolean_condition(
                &condition.kind().name(),
                branches[0].origin().with_file_id(file_id),
            ));
            return None;
        }
        let (then_plan, else_plan) = if ScalarPlanLowerer::expected_enum_key(expected).is_none()
            && branches[1].dot_variant().is_some()
        {
            let else_plan = lower_expression(
                &branches[2],
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                expected,
                diagnostics,
            )?;
            let then_plan = lower_expression(
                &branches[1],
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                Some(else_plan.kind()),
                diagnostics,
            )?;
            (then_plan, else_plan)
        } else {
            let then_plan = lower_expression(
                &branches[1],
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                expected,
                diagnostics,
            )?;
            let else_plan = lower_expression(
                &branches[2],
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                expected.or(Some(then_plan.kind())),
                diagnostics,
            )?;
            (then_plan, else_plan)
        };
        if !type_compatible(then_plan.kind(), else_plan.kind()) {
            diagnostics.push(Diagnostic::invalid_expression_type(
                "if",
                "branches of the same type",
                &format!(
                    "{} and {}",
                    then_plan.kind().name(),
                    else_plan.kind().name()
                ),
                if_expression.origin().with_file_id(file_id),
            ));
            return None;
        }
        let kind = ScalarPlanLowerer::merge_compatible_types(then_plan.kind(), else_plan.kind());
        return Some(TypedExprPlan {
            kind,
            origin: if_expression.origin().with_file_id(file_id),
            node: TypedExprNode::Conditional {
                condition: Box::new(condition),
                then_plan: Box::new(then_plan),
                else_plan: Box::new(else_plan),
            },
        });
    }

    if let Some(match_expression) = expression.match_expression() {
        let Some(scrutinee_expression) = match_expression.scrutinee() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed match expression has no scrutinee",
                match_expression.origin().with_file_id(file_id),
            ));
            return None;
        };
        let scrutinee = lower_expression(
            &scrutinee_expression,
            scope,
            graph,
            parameters,
            values,
            module_bindings,
            types,
            catalog,
            None,
            diagnostics,
        )?;
        let arms = match_expression.arms().collect::<Vec<_>>();
        let mut patterns = Vec::with_capacity(arms.len());
        for arm in &arms {
            let Some(pattern) = arm.pattern() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed match arm has no pattern",
                    arm.origin().with_file_id(file_id),
                ));
                return None;
            };
            patterns.push(pattern);
        }
        let match_plan = ResolvedMatchPlan::build(
            scope,
            graph,
            types,
            scrutinee.kind(),
            &patterns,
            match_expression.origin().with_file_id(file_id),
            diagnostics,
        )?;
        let mut result_type: Option<InputType> = None;
        let mut arm_plans = Vec::with_capacity(arms.len());
        for (index, arm) in arms.iter().enumerate() {
            let Some(value) = arm.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed expression match arm has no value",
                    arm.origin().with_file_id(file_id),
                ));
                return None;
            };
            let mut scoped_values = values.clone();
            if let (Some(binding), InputType::Option(item_type)) =
                (match_plan.binding_name(index), scrutinee.kind())
            {
                scoped_values.insert(binding.to_owned(), item_type.as_ref().clone());
            }
            let arm_plan = lower_expression(
                &value,
                scope,
                graph,
                parameters,
                &scoped_values,
                module_bindings,
                types,
                catalog,
                expected.or(result_type.as_ref()),
                diagnostics,
            )?;
            if let Some(expected_arm) = &result_type {
                if !type_compatible(expected_arm, arm_plan.kind()) {
                    diagnostics.push(Diagnostic::invalid_expression_type(
                        "match",
                        "arms of the same type",
                        &format!("{} and {}", expected_arm.name(), arm_plan.kind().name()),
                        arm.origin().with_file_id(file_id),
                    ));
                    return None;
                }
                result_type = Some(ScalarPlanLowerer::merge_compatible_types(
                    expected_arm,
                    arm_plan.kind(),
                ));
            } else {
                result_type = Some(arm_plan.kind().clone());
            }
            arm_plans.push(arm_plan);
        }
        let kind = result_type.unwrap_or(InputType::Unknown);
        return Some(TypedExprPlan {
            kind,
            origin: match_expression.origin().with_file_id(file_id),
            node: TypedExprNode::Match {
                scrutinee: Box::new(scrutinee),
                match_plan,
                arms: arm_plans,
            },
        });
    }

    if let Some(list) = expression.list() {
        let expected_item = ScalarPlanLowerer::expected_list_item(expected);
        if let Some(comprehension) = list.comprehension() {
            let Some(binding) = comprehension.binding() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed list comprehension has no binding",
                    comprehension.origin().with_file_id(file_id),
                ));
                return None;
            };
            let Some(iterable_expression) = comprehension.iterable() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed list comprehension has no iterable",
                    comprehension.origin().with_file_id(file_id),
                ));
                return None;
            };
            let iterable = lower_expression(
                &iterable_expression,
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                None,
                diagnostics,
            )?;
            let item_type = match iterable.kind() {
                InputType::List(item_type) => item_type.as_ref().clone(),
                found => {
                    diagnostics.push(Diagnostic::non_iterable_expression(
                        &found.name(),
                        iterable_expression.origin().with_file_id(file_id),
                    ));
                    return None;
                }
            };
            let mut scoped_values = values.clone();
            scoped_values.insert(binding.text().to_owned(), item_type);
            let filter = if let Some(filter_expression) = comprehension.filter() {
                let plan = lower_expression(
                    &filter_expression,
                    scope,
                    graph,
                    parameters,
                    &scoped_values,
                    module_bindings,
                    types,
                    catalog,
                    Some(&InputType::Bool),
                    diagnostics,
                )?;
                if !type_compatible(&InputType::Bool, plan.kind()) {
                    diagnostics.push(Diagnostic::non_boolean_condition(
                        &plan.kind().name(),
                        filter_expression.origin().with_file_id(file_id),
                    ));
                    return None;
                }
                Some(Box::new(plan))
            } else {
                None
            };
            let Some(element_expression) = comprehension.element() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed list comprehension has no element expression",
                    comprehension.origin().with_file_id(file_id),
                ));
                return None;
            };
            let element = lower_expression(
                &element_expression,
                scope,
                graph,
                parameters,
                &scoped_values,
                module_bindings,
                types,
                catalog,
                expected_item,
                diagnostics,
            )?;
            let kind = InputType::List(Box::new(element.kind().clone()));
            return Some(TypedExprPlan {
                kind,
                origin: comprehension.origin().with_file_id(file_id),
                node: TypedExprNode::ListComprehension {
                    binding: binding.text().to_owned(),
                    iterable: Box::new(iterable),
                    filter,
                    element: Box::new(element),
                },
            });
        }

        let mut item_type: Option<InputType> = None;
        let mut items = Vec::new();
        for item in list.items() {
            let plan = lower_expression(
                &item,
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                expected_item.or(item_type.as_ref()),
                diagnostics,
            )?;
            if let Some(expected_type) = &item_type {
                if !type_compatible(expected_type, plan.kind()) {
                    diagnostics.push(Diagnostic::invalid_expression_type(
                        "list",
                        "items of one type",
                        &format!("{} and {}", expected_type.name(), plan.kind().name()),
                        item.origin().with_file_id(file_id),
                    ));
                    return None;
                }
                item_type = Some(ScalarPlanLowerer::merge_compatible_types(
                    expected_type,
                    plan.kind(),
                ));
            } else {
                item_type = Some(plan.kind().clone());
            }
            items.push(plan);
        }
        return Some(TypedExprPlan {
            kind: InputType::List(Box::new(item_type.unwrap_or(InputType::Unknown))),
            origin: list.origin().with_file_id(file_id),
            node: TypedExprNode::List(items),
        });
    }

    if let Some(record) = expression.record() {
        let expected_fields = ScalarPlanLowerer::expected_record_fields(expected);
        let mut field_types = IndexMap::new();
        let mut fields = Vec::new();
        for argument in record.arguments() {
            let Some(name) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed record field has no name",
                    argument.origin().with_file_id(file_id),
                ));
                return None;
            };
            let name_text = name.text().to_owned();
            if field_types.contains_key(&name_text) {
                diagnostics.push(Diagnostic::invalid_expression_type(
                    "record",
                    "unique field names",
                    &format!("duplicate field `{name_text}`"),
                    SourceSpan::from_range(name.text_range()).with_file_id(file_id),
                ));
                return None;
            }
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed record field has no value",
                    argument.origin().with_file_id(file_id),
                ));
                return None;
            };
            let plan = lower_expression(
                &value,
                scope,
                graph,
                parameters,
                values,
                module_bindings,
                types,
                catalog,
                expected_fields.and_then(|map| map.get(&name_text)),
                diagnostics,
            )?;
            field_types.insert(name_text.clone(), plan.kind().clone());
            fields.push((name_text, plan));
        }
        return Some(TypedExprPlan {
            kind: InputType::Record(field_types),
            origin: record.origin().with_file_id(file_id),
            node: TypedExprNode::Record(fields),
        });
    }

    if let Some(range) = expression.integer_range() {
        let Some((start, end)) = range.bounds() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed inclusive integer range has no bounds",
                expression.origin().with_file_id(file_id),
            ));
            return None;
        };
        let start_value = match start.text().parse::<i64>() {
            Ok(value) => value,
            Err(_) => {
                diagnostics.push(Diagnostic::expression_overflow(
                    SourceSpan::from_range(start.text_range()).with_file_id(file_id),
                ));
                return None;
            }
        };
        let end_value = match end.text().parse::<i64>() {
            Ok(value) => value,
            Err(_) => {
                diagnostics.push(Diagnostic::expression_overflow(
                    SourceSpan::from_range(end.text_range()).with_file_id(file_id),
                ));
                return None;
            }
        };
        return Some(TypedExprPlan {
            kind: InputType::List(Box::new(InputType::Int)),
            origin: expression.origin().with_file_id(file_id),
            node: TypedExprNode::InclusiveRange {
                start: start_value,
                end: end_value,
            },
        });
    }

    let tokens = expression
        .tokens()
        .map(|token| PlanToken {
            kind: token.kind(),
            text: token.text().to_owned(),
            origin: SourceSpan::from_range(token.text_range()).with_file_id(file_id),
        })
        .collect::<Vec<_>>();
    if tokens.len() > MAX_EXPRESSION_NODES {
        diagnostics.push(Diagnostic::expression_budget_exceeded(
            tokens[MAX_EXPRESSION_NODES].origin,
        ));
        return None;
    }
    let mut lowerer = ScalarPlanLowerer {
        tokens,
        position: 0,
        nodes: 0,
        scope,
        graph,
        file_id,
        parameters,
        values,
        module_bindings,
        types,
        calls: expression.calls().collect(),
        catalog,
        diagnostics,
        expression_origin: expression.origin().with_file_id(file_id),
    };
    let plan = lowerer.parse_binary(0, expected)?;
    if let Some(token) = lowerer.current() {
        lowerer
            .diagnostics
            .push(Diagnostic::invalid_expression_type(
                &token.text,
                "a complete expression",
                "trailing syntax",
                token.origin,
            ));
        return None;
    }
    Some(plan)
}

struct ScalarPlanLowerer<'a> {
    tokens: Vec<PlanToken>,
    position: usize,
    nodes: usize,
    scope: &'a [ModuleId],
    graph: &'a ModuleGraph,
    file_id: u32,
    parameters: &'a IndexMap<String, InputType>,
    values: &'a IndexMap<String, InputType>,
    module_bindings: &'a IndexMap<(ModuleId, String), InputType>,
    types: &'a TypeCatalog,
    calls: Vec<syntax::CallExpression>,
    catalog: Option<&'a CallableCatalog>,
    diagnostics: &'a mut Vec<Diagnostic>,
    expression_origin: SourceSpan,
}

impl ScalarPlanLowerer<'_> {
    fn parse_binary(
        &mut self,
        minimum_precedence: u8,
        expected: Option<&InputType>,
    ) -> Option<TypedExprPlan> {
        let mut left = if Self::expected_enum_key(expected).is_none()
            && self.starts_with_dot_variant_equality(minimum_precedence)
        {
            let dot = self.tokens[self.position].clone();
            let variant = self.tokens[self.position + 1].clone();
            let operator = self.tokens[self.position + 2].clone();
            self.bump_budget(dot.origin)?;
            self.bump_budget(operator.origin)?;
            self.position += 3;
            let precedence = Self::binary_precedence(operator.kind).unwrap_or(0);
            let right = self.parse_binary(precedence + 1, None)?;
            let left = self.resolve_dot_variant(&dot, &variant, Some(right.kind()))?;
            let kind = self.binary_result_type(left.kind(), &operator, right.kind())?;
            TypedExprPlan {
                kind,
                origin: left.origin().cover(right.origin()),
                node: TypedExprNode::Binary {
                    operator: BinaryOperator::from_kind(operator.kind),
                    operator_origin: operator.origin,
                    left: Box::new(left),
                    right: Box::new(right),
                },
            }
        } else {
            self.parse_prefix(expected)?
        };
        while let Some(operator) = self.current().cloned() {
            let Some(precedence) = Self::binary_precedence(operator.kind) else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            self.bump_budget(operator.origin)?;
            self.position += 1;
            let right_expected = match operator.kind {
                SyntaxKind::EqEq | SyntaxKind::NotEq => Some(left.kind().clone()),
                SyntaxKind::Coalesce => match left.kind() {
                    InputType::Option(inner) if !matches!(inner.as_ref(), InputType::Unknown) => {
                        Some(inner.as_ref().clone())
                    }
                    _ => expected.cloned(),
                },
                _ => None,
            };
            let right = self.parse_binary(precedence + 1, right_expected.as_ref())?;
            let kind = self.binary_result_type(left.kind(), &operator, right.kind())?;
            left = TypedExprPlan {
                kind,
                origin: left.origin().cover(right.origin()),
                node: TypedExprNode::Binary {
                    operator: BinaryOperator::from_kind(operator.kind),
                    operator_origin: operator.origin,
                    left: Box::new(left),
                    right: Box::new(right),
                },
            };
        }
        Some(left)
    }

    fn starts_with_dot_variant_equality(&self, minimum_precedence: u8) -> bool {
        let Some([dot, variant, operator]) = self.tokens.get(self.position..self.position + 3)
        else {
            return false;
        };
        dot.kind == SyntaxKind::Dot
            && Self::is_variant_token(variant.kind)
            && matches!(operator.kind, SyntaxKind::EqEq | SyntaxKind::NotEq)
            && Self::binary_precedence(operator.kind).is_some_and(|p| p >= minimum_precedence)
    }

    fn has_call_at(&self, start: u32) -> bool {
        self.calls.iter().any(|call| call.origin().start() == start)
    }

    fn parse_prefix(&mut self, expected: Option<&InputType>) -> Option<TypedExprPlan> {
        let token = self.current().cloned().or_else(|| {
            self.diagnostics.push(Diagnostic::invalid_expression_type(
                "<end>",
                "an expression",
                "end of expression",
                self.expression_origin,
            ));
            None
        })?;
        self.bump_budget(token.origin)?;
        match token.kind {
            SyntaxKind::Bang | SyntaxKind::Minus => {
                self.position += 1;
                let operand = self.parse_prefix(None)?;
                let operator = UnaryOperator::from_kind(token.kind);
                let kind = match operator {
                    UnaryOperator::Not if type_compatible(&InputType::Bool, operand.kind()) => {
                        InputType::Bool
                    }
                    UnaryOperator::Negate
                        if matches!(operand.kind(), InputType::Int | InputType::Decimal) =>
                    {
                        operand.kind().clone()
                    }
                    UnaryOperator::Not => {
                        return self.invalid("!", "bool", &operand.kind().name(), token.origin);
                    }
                    UnaryOperator::Negate => {
                        return self.invalid(
                            "-",
                            "int or decimal",
                            &operand.kind().name(),
                            token.origin,
                        );
                    }
                };
                Some(TypedExprPlan {
                    kind,
                    origin: token.origin.cover(operand.origin()),
                    node: TypedExprNode::Unary {
                        operator,
                        operator_origin: token.origin,
                        operand: Box::new(operand),
                    },
                })
            }
            SyntaxKind::LeftParen => {
                self.position += 1;
                let plan = self.parse_binary(0, expected)?;
                if self
                    .current()
                    .is_some_and(|token| token.kind == SyntaxKind::RightParen)
                {
                    self.position += 1;
                    Some(plan)
                } else {
                    self.invalid("(", "a closing `)`", "unclosed expression", token.origin)
                }
            }
            SyntaxKind::Dot => {
                let dot = token;
                self.position += 1;
                let Some(variant) = self.current().cloned() else {
                    return self.invalid(".", "a variant name", "end of expression", dot.origin);
                };
                if !Self::is_variant_token(variant.kind) {
                    return self.invalid(
                        ".",
                        "a variant name",
                        variant.kind.description(),
                        variant.origin,
                    );
                }
                self.position += 1;
                self.resolve_dot_variant(&dot, &variant, expected)
            }
            SyntaxKind::StringLiteral => {
                self.position += 1;
                let value = match Self::decode_string_literal(&token.text, token.origin) {
                    Ok(value) => value,
                    Err(error) => {
                        self.diagnostics.push(error);
                        return None;
                    }
                };
                Some(TypedExprPlan {
                    kind: InputType::String,
                    origin: token.origin,
                    node: TypedExprNode::Literal(InputValue::String(value)),
                })
            }
            SyntaxKind::IntegerLiteral => {
                self.position += 1;
                let value = match token.text.parse::<i64>() {
                    Ok(value) => value,
                    Err(_) => {
                        self.diagnostics
                            .push(Diagnostic::expression_overflow(token.origin));
                        return None;
                    }
                };
                Some(TypedExprPlan {
                    kind: InputType::Int,
                    origin: token.origin,
                    node: TypedExprNode::Literal(InputValue::Int(value)),
                })
            }
            SyntaxKind::DecimalLiteral => {
                self.position += 1;
                let value = match token.text.parse::<DecimalValue>() {
                    Ok(value) => value,
                    Err(_) => {
                        self.diagnostics
                            .push(Diagnostic::expression_overflow(token.origin));
                        return None;
                    }
                };
                Some(TypedExprPlan {
                    kind: InputType::Decimal,
                    origin: token.origin,
                    node: TypedExprNode::Literal(InputValue::Decimal(value)),
                })
            }
            SyntaxKind::NoneKeyword => {
                self.position += 1;
                Some(TypedExprPlan {
                    kind: InputType::Option(Box::new(InputType::Unknown)),
                    origin: token.origin,
                    node: TypedExprNode::Literal(InputValue::Option(None)),
                })
            }
            SyntaxKind::Identifier if self.has_call_at(token.origin.start()) => self.parse_call(),
            SyntaxKind::Identifier => self.parse_name(),
            _ => self.invalid(
                &token.text,
                "a typed expression",
                token.kind.description(),
                token.origin,
            ),
        }
    }

    fn parse_name(&mut self) -> Option<TypedExprPlan> {
        let first = self.current().cloned()?;
        self.position += 1;
        let mut path = vec![first.clone()];
        let mut optional_path = vec![false];
        while self
            .current()
            .is_some_and(|token| matches!(token.kind, SyntaxKind::Dot | SyntaxKind::OptionalDot))
        {
            let optional = self.current()?.kind == SyntaxKind::OptionalDot;
            self.position += 1;
            let member = self.current().cloned()?;
            if member.kind != SyntaxKind::Identifier {
                self.diagnostics
                    .push(Diagnostic::unknown_member(&member.text, member.origin));
                return None;
            }
            self.position += 1;
            path.push(member);
            optional_path.push(optional);
        }
        if path.len() == 1 && matches!(first.text.as_str(), "true" | "false") {
            return Some(TypedExprPlan {
                kind: InputType::Bool,
                origin: first.origin,
                node: TypedExprNode::Literal(InputValue::Bool(first.text == "true")),
            });
        }
        if path.len() == 2
            && !optional_path[1]
            && !self.values.contains_key(&first.text)
            && let Some((enum_key, enum_type)) =
                self.types.resolve_local_enum(self.scope, &first.text)
            && enum_type.contains(&path[1].text)
        {
            return Some(TypedExprPlan {
                kind: InputType::Enum(enum_key.clone()),
                origin: first.origin.cover(path[1].origin),
                node: TypedExprNode::Literal(InputValue::Enum(EnumValue::new(
                    &enum_key,
                    &path[1].text,
                ))),
            });
        }
        if path.len() == 3
            && !optional_path[1]
            && !optional_path[2]
            && !self.values.contains_key(&first.text)
            && let Some((enum_key, enum_type)) = self.types.resolve_qualified_enum(
                self.scope,
                self.graph,
                &first.text,
                &path[1].text,
            )
        {
            if enum_type.contains(&path[2].text) {
                return Some(TypedExprPlan {
                    kind: InputType::Enum(enum_key.clone()),
                    origin: first.origin.cover(path[2].origin),
                    node: TypedExprNode::Literal(InputValue::Enum(EnumValue::new(
                        &enum_key,
                        &path[2].text,
                    ))),
                });
            }
            self.diagnostics.push(Diagnostic::unknown_match_variant(
                enum_key.display_name(),
                &path[2].text,
                first.origin.cover(path[2].origin),
            ));
            return None;
        }

        let (root, mut kind, member_start) = if first.text == "params" {
            let member = path.get(1).or_else(|| {
                self.diagnostics
                    .push(Diagnostic::unknown_member("<missing>", first.origin));
                None
            })?;
            if optional_path[1] {
                return self.invalid(
                    "?.",
                    "a parameter value before optional access",
                    "`params` namespace",
                    member.origin,
                );
            }
            let kind = self.parameters.get(&member.text).cloned().or_else(|| {
                self.diagnostics
                    .push(Diagnostic::unknown_member(&member.text, member.origin));
                None
            })?;
            (NameRoot::Params(member.text.clone()), kind, 2)
        } else if let Some(kind) = self.values.get(&first.text).cloned() {
            (NameRoot::Value(first.text.clone()), kind, 1)
        } else if let Some(target_mod) = self.graph.resolve_alias_in_scope(self.scope, &first.text)
        {
            let member = path.get(1).or_else(|| {
                self.diagnostics
                    .push(Diagnostic::unknown_member("<missing>", first.origin));
                None
            })?;
            if optional_path[1] {
                return self.invalid(
                    "?.",
                    "a value before optional access",
                    "an import alias",
                    member.origin,
                );
            }
            let kind = self
                .module_bindings
                .get(&(target_mod, member.text.clone()))
                .cloned()
                .or_else(|| {
                    self.diagnostics
                        .push(Diagnostic::unknown_member(&member.text, member.origin));
                    None
                })?;
            (
                NameRoot::ModuleBinding(target_mod, member.text.clone()),
                kind,
                2,
            )
        } else {
            self.diagnostics
                .push(Diagnostic::undefined_name(&first.text, first.origin));
            return None;
        };

        let mut planned_members = Vec::with_capacity(path.len().saturating_sub(member_start));
        for index in member_start..path.len() {
            let member = &path[index];
            let optional = optional_path[index];
            kind = if optional {
                let InputType::Option(item_type) = kind else {
                    return self.invalid("?.", "an option value", &kind.name(), member.origin);
                };
                let InputType::Record(fields) = item_type.as_ref() else {
                    return self.invalid(
                        "?.",
                        "an option containing a record",
                        &item_type.name(),
                        member.origin,
                    );
                };
                let field_type = fields.get(&member.text).cloned().or_else(|| {
                    self.diagnostics
                        .push(Diagnostic::unknown_member(&member.text, member.origin));
                    None
                })?;
                match field_type {
                    field_type @ InputType::Option(_) => field_type,
                    field_type => InputType::Option(Box::new(field_type)),
                }
            } else {
                let InputType::Record(fields) = kind else {
                    return self.invalid(".", "a record value", &kind.name(), member.origin);
                };
                fields.get(&member.text).cloned().or_else(|| {
                    self.diagnostics
                        .push(Diagnostic::unknown_member(&member.text, member.origin));
                    None
                })?
            };
            planned_members.push(NameMember {
                name: member.text.clone(),
                optional,
                origin: member.origin,
            });
        }
        Some(TypedExprPlan {
            kind,
            origin: first
                .origin
                .cover(path.last().map_or(first.origin, |token| token.origin)),
            node: TypedExprNode::Name {
                root,
                members: planned_members,
            },
        })
    }

    fn parse_call(&mut self) -> Option<TypedExprPlan> {
        let start = self.current()?.origin.start();
        let call = self
            .calls
            .iter()
            .find(|call| call.origin().start() == start)
            .cloned()
            .or_else(|| {
                self.diagnostics.push(Diagnostic::internal_invariant(
                    "parsed call tokens have no call-expression node",
                    self.expression_origin,
                ));
                None
            })?;
        let call_origin = call.origin().with_file_id(self.file_id);
        let display_name = call
            .callee_display()
            .map_or_else(|| "<call>".to_owned(), |(name, _)| name);
        let Some(catalog) = self.catalog else {
            self.diagnostics
                .push(Diagnostic::unknown_callable(&display_name, call_origin));
            return None;
        };
        let (key, spec) = match catalog.resolve_call(self.scope, self.graph, &call) {
            Ok(resolved) => resolved,
            Err(error) => {
                self.diagnostics.push(error);
                return None;
            }
        };
        let CallableSpecRef::Function(function) = spec else {
            self.diagnostics.push(Diagnostic::callable_kind_mismatch(
                &display_name,
                "a data function",
                spec.kind_name(),
                call_origin,
            ));
            return None;
        };
        let mut shape_diagnostics = Vec::new();
        let expressions = CallableCatalog::validate_argument_shape(
            &display_name,
            &function.parameters,
            &call,
            &mut shape_diagnostics,
        );
        if !shape_diagnostics.is_empty() {
            for mut diag in shape_diagnostics {
                diag.set_file_id_if_root(self.file_id);
                self.diagnostics.push(diag);
            }
            return None;
        }
        let mut arguments = Vec::with_capacity(expressions.len());
        for (parameter, expression) in function.parameters.iter().zip(expressions) {
            let Some(expression) = expression else {
                arguments.push(None);
                continue;
            };
            let plan = lower_expression(
                &expression,
                self.scope,
                self.graph,
                self.parameters,
                self.values,
                self.module_bindings,
                self.types,
                self.catalog,
                Some(&parameter.kind),
                self.diagnostics,
            )?;
            if !type_compatible(&parameter.kind, plan.kind()) {
                self.diagnostics
                    .push(Diagnostic::callable_argument_type_mismatch(
                        &display_name,
                        &parameter.name,
                        &parameter.kind.name(),
                        &plan.kind().name(),
                        expression.origin().with_file_id(self.file_id),
                    ));
                return None;
            }
            arguments.push(Some(plan));
        }
        let end = call.origin().end();
        while self
            .current()
            .is_some_and(|token| token.origin.start() < end)
        {
            self.position += 1;
        }
        Some(TypedExprPlan {
            kind: function.return_type.clone(),
            origin: call_origin,
            node: TypedExprNode::FunctionCall { key, arguments },
        })
    }

    fn binary_result_type(
        &mut self,
        left: &InputType,
        operator: &PlanToken,
        right: &InputType,
    ) -> Option<InputType> {
        let found = format!("{} and {}", left.name(), right.name());
        match operator.kind {
            SyntaxKind::Plus
                if left == right
                    && matches!(
                        left,
                        InputType::String | InputType::Int | InputType::Decimal
                    ) =>
            {
                Some(left.clone())
            }
            SyntaxKind::Asterisk => match (left, right) {
                (InputType::Int, InputType::Int) => Some(InputType::Int),
                (InputType::Decimal, InputType::Decimal)
                | (InputType::Int, InputType::Decimal)
                | (InputType::Decimal, InputType::Int) => Some(InputType::Decimal),
                _ => self.invalid(
                    "*",
                    "two ints, two decimals, or one int and one decimal",
                    &found,
                    operator.origin,
                ),
            },
            SyntaxKind::AmpAmp | SyntaxKind::PipePipe
                if type_compatible(&InputType::Bool, left)
                    && type_compatible(&InputType::Bool, right) =>
            {
                Some(InputType::Bool)
            }
            SyntaxKind::EqEq | SyntaxKind::NotEq if type_compatible(left, right) => {
                Some(InputType::Bool)
            }
            SyntaxKind::Less | SyntaxKind::LessEq | SyntaxKind::Greater | SyntaxKind::GreaterEq
                if left == right
                    && matches!(
                        left,
                        InputType::String | InputType::Int | InputType::Decimal
                    ) =>
            {
                Some(InputType::Bool)
            }
            SyntaxKind::Coalesce => {
                let InputType::Option(item_type) = left else {
                    return self.invalid("??", "an option on the left", &found, operator.origin);
                };
                if type_compatible(item_type, right) {
                    Some(Self::merge_compatible_types(item_type, right))
                } else {
                    self.invalid(
                        "??",
                        "a fallback matching the option item type",
                        &found,
                        operator.origin,
                    )
                }
            }
            SyntaxKind::Plus => self.invalid(
                "+",
                "two strings, two ints, or two decimals",
                &found,
                operator.origin,
            ),
            SyntaxKind::AmpAmp | SyntaxKind::PipePipe => {
                self.invalid(&operator.text, "two bool values", &found, operator.origin)
            }
            SyntaxKind::EqEq | SyntaxKind::NotEq => self.invalid(
                &operator.text,
                "two values of the same type",
                &found,
                operator.origin,
            ),
            SyntaxKind::Less | SyntaxKind::LessEq | SyntaxKind::Greater | SyntaxKind::GreaterEq => {
                self.invalid(
                    &operator.text,
                    "two strings, two ints, or two decimals",
                    &found,
                    operator.origin,
                )
            }
            _ => None,
        }
    }

    fn resolve_dot_variant(
        &mut self,
        dot: &PlanToken,
        variant: &PlanToken,
        expected: Option<&InputType>,
    ) -> Option<TypedExprPlan> {
        let origin = dot.origin.cover(variant.origin);
        let Some(enum_key) = Self::expected_enum_key(expected) else {
            return self.invalid(
                ".",
                "a known enum type context for dot-shorthand variant",
                &format!(".{}", variant.text),
                origin,
            );
        };
        let enum_type = self
            .types
            .enum_type(enum_key)
            .expect("resolved enum type must remain in its catalog");
        if !enum_type.contains(&variant.text) {
            self.diagnostics.push(Diagnostic::unknown_match_variant(
                enum_key.display_name(),
                &variant.text,
                origin,
            ));
            return None;
        }
        Some(TypedExprPlan {
            kind: InputType::Enum(enum_key.clone()),
            origin,
            node: TypedExprNode::Literal(InputValue::Enum(EnumValue::new(enum_key, &variant.text))),
        })
    }

    fn bump_budget(&mut self, origin: SourceSpan) -> Option<()> {
        self.nodes += 1;
        if self.nodes > MAX_EXPRESSION_NODES {
            self.diagnostics
                .push(Diagnostic::expression_budget_exceeded(origin));
            None
        } else {
            Some(())
        }
    }

    fn invalid<T>(
        &mut self,
        operator: &str,
        expected: &str,
        found: &str,
        origin: SourceSpan,
    ) -> Option<T> {
        self.diagnostics.push(Diagnostic::invalid_expression_type(
            operator, expected, found, origin,
        ));
        None
    }

    fn current(&self) -> Option<&PlanToken> {
        self.tokens.get(self.position)
    }

    const fn is_variant_token(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Identifier
                | SyntaxKind::NoneKeyword
                | SyntaxKind::IfKeyword
                | SyntaxKind::ElseKeyword
                | SyntaxKind::ForKeyword
                | SyntaxKind::InKeyword
                | SyntaxKind::MatchKeyword
        )
    }

    fn expected_enum_key(expected: Option<&InputType>) -> Option<&EnumKey> {
        match expected {
            Some(InputType::Enum(key)) => Some(key),
            Some(InputType::Option(inner)) => match inner.as_ref() {
                InputType::Enum(key) => Some(key),
                _ => None,
            },
            _ => None,
        }
    }

    fn expected_list_item(expected: Option<&InputType>) -> Option<&InputType> {
        match expected {
            Some(InputType::List(item)) => Some(item.as_ref()),
            Some(InputType::Option(inner)) => match inner.as_ref() {
                InputType::List(item) => Some(item.as_ref()),
                _ => None,
            },
            _ => None,
        }
    }

    fn expected_record_fields(
        expected: Option<&InputType>,
    ) -> Option<&IndexMap<String, InputType>> {
        match expected {
            Some(InputType::Record(fields)) => Some(fields),
            Some(InputType::Option(inner)) => match inner.as_ref() {
                InputType::Record(fields) => Some(fields),
                _ => None,
            },
            _ => None,
        }
    }

    fn merge_compatible_types(left: &InputType, right: &InputType) -> InputType {
        match (left, right) {
            (InputType::Unknown, found) | (found, InputType::Unknown) => found.clone(),
            (InputType::List(left), InputType::List(right)) => {
                InputType::List(Box::new(Self::merge_compatible_types(left, right)))
            }
            (InputType::Option(left), InputType::Option(right)) => {
                InputType::Option(Box::new(Self::merge_compatible_types(left, right)))
            }
            _ => left.clone(),
        }
    }

    const fn binary_precedence(kind: SyntaxKind) -> Option<u8> {
        match kind {
            SyntaxKind::Coalesce => Some(0),
            SyntaxKind::PipePipe => Some(1),
            SyntaxKind::AmpAmp => Some(2),
            SyntaxKind::EqEq | SyntaxKind::NotEq => Some(3),
            SyntaxKind::Less | SyntaxKind::LessEq | SyntaxKind::Greater | SyntaxKind::GreaterEq => {
                Some(4)
            }
            SyntaxKind::Plus => Some(5),
            SyntaxKind::Asterisk => Some(6),
            _ => None,
        }
    }

    fn decode_string_literal(raw: &str, origin: SourceSpan) -> Result<String, Diagnostic> {
        if raw.len() < 2 {
            return Err(Diagnostic::invalid_string_escape(raw, origin));
        }
        let content = &raw[1..raw.len() - 1];
        let mut text = String::new();
        let mut cursor = 0;
        while cursor < content.len() {
            let character = content[cursor..]
                .chars()
                .next()
                .expect("cursor is inside a non-empty string literal");
            if character != '\\' {
                text.push(character);
                cursor += character.len_utf8();
                continue;
            }
            let escape_start = cursor;
            cursor += 1;
            let Some(escaped) = content[cursor..].chars().next() else {
                return Err(Diagnostic::invalid_string_escape(
                    "\\",
                    origin.byte_subspan(escape_start + 1, 1),
                ));
            };
            let decoded = match escaped {
                'n' => {
                    cursor += 1;
                    '\n'
                }
                'r' => {
                    cursor += 1;
                    '\r'
                }
                't' => {
                    cursor += 1;
                    '\t'
                }
                '\\' => {
                    cursor += 1;
                    '\\'
                }
                '"' => {
                    cursor += 1;
                    '"'
                }
                '\'' => {
                    cursor += 1;
                    '\''
                }
                'u' if content[cursor + 1..].starts_with('{') => {
                    let digits_start = cursor + 2;
                    let Some(relative_end) = content[digits_start..].find('}') else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..],
                            origin.byte_subspan(escape_start + 1, content.len() - escape_start),
                        ));
                    };
                    let digits_end = digits_start + relative_end;
                    let digits = &content[digits_start..digits_end];
                    let Some(value) = (!digits.is_empty())
                        .then(|| u32::from_str_radix(digits, 16).ok())
                        .flatten()
                        .and_then(char::from_u32)
                    else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..=digits_end],
                            origin.byte_subspan(escape_start + 1, digits_end + 1 - escape_start),
                        ));
                    };
                    cursor = digits_end + 1;
                    value
                }
                _ => {
                    let length = 1 + escaped.len_utf8();
                    return Err(Diagnostic::invalid_string_escape(
                        &content[escape_start..escape_start + length],
                        origin.byte_subspan(escape_start + 1, length),
                    ));
                }
            };
            text.push(decoded);
        }
        Ok(text)
    }
}

impl UnaryOperator {
    fn from_kind(kind: SyntaxKind) -> Self {
        match kind {
            SyntaxKind::Bang => Self::Not,
            SyntaxKind::Minus => Self::Negate,
            _ => unreachable!("parser exposes only supported unary operators"),
        }
    }
}

impl BinaryOperator {
    fn from_kind(kind: SyntaxKind) -> Self {
        match kind {
            SyntaxKind::Plus => Self::Add,
            SyntaxKind::Asterisk => Self::Multiply,
            SyntaxKind::AmpAmp => Self::And,
            SyntaxKind::PipePipe => Self::Or,
            SyntaxKind::EqEq => Self::Equal,
            SyntaxKind::NotEq => Self::NotEqual,
            SyntaxKind::Less => Self::Less,
            SyntaxKind::LessEq => Self::LessEqual,
            SyntaxKind::Greater => Self::Greater,
            SyntaxKind::GreaterEq => Self::GreaterEqual,
            SyntaxKind::Coalesce => Self::Coalesce,
            _ => unreachable!("parser exposes only supported binary operators"),
        }
    }
}

pub(super) fn type_compatible(expected: &InputType, found: &InputType) -> bool {
    match (expected, found) {
        (InputType::Unknown, _) | (_, InputType::Unknown) => true,
        (InputType::List(expected), InputType::List(found)) => type_compatible(expected, found),
        (InputType::Option(expected), InputType::Option(found)) => type_compatible(expected, found),
        (InputType::Record(expected), InputType::Record(found)) => {
            expected.len() == found.len()
                && expected.iter().all(|(name, expected)| {
                    found
                        .get(name)
                        .is_some_and(|found| type_compatible(expected, found))
                })
        }
        _ => expected == found,
    }
}
