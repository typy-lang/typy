//! Checks expressions and gives each its type.

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId};
use typy_source::syntax::{CompareOperator, Constant, Expr};

use super::BodyChecker;
use super::slice::Bounds;
use crate::typed::{SpreadKind, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks an expression; a `ctypes` class is refused unless the caller allowed it.
    pub(super) fn expression(&mut self, expression: &Expr) -> TypedExpr {
        let allowed = std::mem::take(&mut self.class_allowed);
        let typed = self.expression_or_class(expression);
        if allowed {
            return typed;
        }
        self.refuse_class(typed)
    }

    /// Checks an expression that may be a `ctypes` class, which a call, a `*`, `POINTER`
    /// and `sizeof` take (FFI-03).
    #[allow(clippy::too_many_lines, reason = "one arm per expression kind")]
    pub(super) fn expression_or_class(&mut self, expression: &Expr) -> TypedExpr {
        let span = expression.span();
        if let Some(each) = self.each_member(expression) {
            return each;
        }
        if let Some(chain) = self.union_chain(expression) {
            return chain;
        }
        if let Some(folded) = self.version_info_use(expression) {
            return folded;
        }
        if let Some(part) = self.exception_part_use(expression) {
            return part;
        }
        if let Some(value) = self.typing_value(expression) {
            return value;
        }
        match expression {
            Expr::Constant { value, .. } => {
                let constant = match value {
                    Constant::None => TypedConstant::None,
                    Constant::Bool(value) => TypedConstant::Bool(*value),
                    Constant::Int(digits) => TypedConstant::Int(digits.clone()),
                    Constant::Float(value) => TypedConstant::Float(*value),
                    Constant::Str(value) => TypedConstant::Str(value.clone()),
                    Constant::StrPoints(points) => TypedConstant::StrPoints(points.clone()),
                    Constant::Bytes(value) => TypedConstant::Bytes(value.clone()),
                    // The subset check reports an imaginary literal.
                    Constant::Complex { .. } => {
                        return Self::typed(
                            TypedExprKind::Constant(TypedConstant::None),
                            Type::Error,
                            span,
                        );
                    }
                    // `...` reaches here only as a type argument of a subscript that is no
                    // typing value (TYP-18).
                    Constant::Ellipsis => {
                        return self.error(
                            Diagnostic::new(
                                DiagnosticCode::error(202),
                                span,
                                "`...` as a value cannot be compiled by TyPy with CPython's \
                                 meaning",
                            )
                            .with_rule(RuleId::STD_04),
                            span,
                        );
                    }
                };
                let ty = constant.ty();
                self.program.makes_surrogates |= constant.holds_unescapable_surrogate();
                Self::typed(TypedExprKind::Constant(constant), ty, span)
            }
            Expr::Name { id, .. } => {
                let read = self.name(id, span);
                if matches!(read.ty, Type::ForeignLibrary(_)) {
                    return self.library_as_value(id, span);
                }
                read
            }
            Expr::BinOp {
                left,
                operator: typy_source::syntax::BinaryOperator::Mod,
                right,
                ..
            } if let Expr::Constant {
                value: typy_source::syntax::Constant::Str(format),
                span: format_span,
            } = &**left =>
            {
                self.percent_format(format, *format_span, right, span)
            }
            Expr::BinOp {
                left,
                operator,
                right,
                ..
            } => {
                let (written_left, written_right) = (left.as_ref(), right.as_ref());
                let left = self.expression_or_class(left);
                let right = self.expression_or_class(right);
                // `T * length` and `length * T` make an array class (FFI-03).
                if *operator == typy_source::syntax::BinaryOperator::Mult {
                    if let Type::CDataClass(class) = left.ty.clone() {
                        return self.cdata_array_class(class, right, span);
                    }
                    if let Type::CDataClass(class) = right.ty.clone() {
                        return self.cdata_array_class(class, left, span);
                    }
                }
                let left = self.refuse_class(left);
                let right = self.refuse_class(right);
                // Text formatted with `%` and values held as `Any` reads each conversion's
                // value when the program runs, as a format that is not a literal does (TYP-25).
                if right.ty.holds_any()
                    && let Some(formatted) = self.percent_dynamic(*operator, &left, &right, span)
                {
                    return formatted;
                }
                // An operator on an `Any` value is bound to the value's type (TYP-25).
                if left.ty == Type::Any || right.ty == Type::Any {
                    return self.any_binary(
                        (*operator, false),
                        (left, right),
                        (written_left, written_right),
                        span,
                    );
                }
                let left = Self::version_tuple(left);
                let right = Self::version_tuple(right);
                // A member of an `IntEnum` or a `StrEnum` is its value here (CLS-44).
                let (left, right) = self.enum_operands(*operator, (left, right));
                // A `frozendict` merged into a dict is the dict it holds (DAT-18).
                let right = if *operator == typy_source::syntax::BinaryOperator::BitOr
                    && matches!(left.ty, Type::Dict(..))
                {
                    self.frozendict_items(right)
                } else {
                    right
                };
                // An instance's class may define the operator's method (CLS-07).
                let (left, right) = match self.operator_binary(*operator, left, right, span) {
                    super::operator_method::Comparison::Called(call) => return call,
                    super::operator_method::Comparison::Builtin(left, right) => {
                        self.arithmetic_tuples(*operator, left, right)
                    }
                };
                let (left, right) = Self::tuple_operands(*operator, left, right);
                if let Some(formatted) = self.percent_dynamic(*operator, &left, &right, span) {
                    return formatted;
                }
                if let Some(power) = self.any_power(*operator, (&left, &right), span) {
                    return power;
                }
                let (left, right) = Self::bool_operands(*operator, left, right);
                let ty = self.binary_type(*operator, &left, &right, span);
                Self::typed(
                    TypedExprKind::Binary {
                        left: Box::new(left),
                        operator: *operator,
                        right: Box::new(right),
                    },
                    ty,
                    span,
                )
            }
            Expr::UnaryOp {
                operator, operand, ..
            } => {
                // `not` reads only its operand's truth (EXP-09).
                let operand = if *operator == typy_source::syntax::UnaryOperator::Not {
                    self.truth_test(operand)
                } else {
                    self.expression(operand)
                };
                if operand.ty == Type::Any && *operator != typy_source::syntax::UnaryOperator::Not {
                    return self.any_unary(*operator, operand, span);
                }
                // `~` of a flag makes a flag (CLS-44).
                let operand = match operator {
                    typy_source::syntax::UnaryOperator::Not => operand,
                    typy_source::syntax::UnaryOperator::Invert
                        if self.flag_bits(&operand).is_some() =>
                    {
                        operand
                    }
                    _ => self.enum_value(operand),
                };
                if let Some(call) = super::operator_method::unary_name(*operator)
                    .and_then(|name| self.operator_unary(name, &operand, span))
                {
                    return call;
                }
                // `-` and `+` of a `bool` are of the `int` it is (DAT-19).
                let operand = match operator {
                    typy_source::syntax::UnaryOperator::USub
                    | typy_source::syntax::UnaryOperator::UAdd => Self::int_of_bool(operand),
                    _ => operand,
                };
                let ty = self.unary_type(*operator, &operand, span);
                Self::typed(
                    TypedExprKind::Unary {
                        operator: *operator,
                        operand: Box::new(operand),
                    },
                    ty,
                    span,
                )
            }
            Expr::BoolOp {
                operator, values, ..
            } => self.bool_operation(*operator, values, (span, false)),
            Expr::Compare {
                left,
                operators,
                comparators,
                ..
            } => {
                let left_written = left.as_ref();
                let operands = self.comparison_operands(left, comparators, operators);
                // `in` with an `Any` container, or an `Any` value and a built-in collection,
                // looks by the type when the program runs (TYP-25).
                if let [operator @ (CompareOperator::In | CompareOperator::NotIn)] =
                    operators.as_slice()
                    && let [value, container] = operands.as_slice()
                    && (container.ty == Type::Any
                        || (value.ty == Type::Any && is_collection(&container.ty)))
                {
                    let negated = *operator == CompareOperator::NotIn;
                    let mut operands = operands;
                    let container = operands
                        .pop()
                        .unwrap_or_else(|| unreachable!("two operands"));
                    let value = operands
                        .pop()
                        .unwrap_or_else(|| unreachable!("two operands"));
                    return if container.ty == Type::Any {
                        self.any_contains((value, container), negated, span)
                    } else {
                        Self::any_value_in((value, container), negated, span)
                    };
                }
                // An ordering of an `Any` value is bound to the value's type (TYP-25).
                if let [
                    operator @ (CompareOperator::Lt
                    | CompareOperator::LtE
                    | CompareOperator::Gt
                    | CompareOperator::GtE),
                ] = operators.as_slice()
                    && operands.len() == 2
                    && operands.iter().any(|operand| operand.ty == Type::Any)
                {
                    let mut operands = operands;
                    let right = operands
                        .pop()
                        .unwrap_or_else(|| unreachable!("two operands"));
                    let left = operands
                        .pop()
                        .unwrap_or_else(|| unreachable!("two operands"));
                    let written = (left_written, &comparators[0]);
                    return self.any_ordering(*operator, (left, right), written, span);
                }
                let operands = self.enum_containers(operators, operands);
                // An instance of a class derived from `dict` or `list` compares as it, unless
                // its class defines its own comparison (CLS-48).
                let operands = Self::built_in_operands(operators, operands);
                let operands = self.enum_values_compared(operators, operands);
                // What the comparison shows of a variable, read before a `bool` is compared as
                // an `int` (TYP-28).
                let narrowing = match (operators.as_slice(), operands.as_slice()) {
                    ([operator], [left, right]) => {
                        self.literal_test(*operator, left, right).map(Box::new)
                    }
                    _ => None,
                };
                let operands = Self::objects_compared(operators, operands);
                let mut operands = Self::numbers_compared(operators, operands);
                let mut comparators = operands.split_off(1);
                let mut left = operands.remove(0);
                // `sys.version_info` held as a value compares as CPython compares it (LIB-16).
                if let ([operator], [right]) = (operators.as_slice(), comparators.as_slice())
                    && let Some(folded) = Self::version_comparison(*operator, &left, right, span)
                {
                    return folded;
                }
                // `type(x) is C` narrows an `object` `x` (TYP-23).
                if let ([operator], [right]) = (operators.as_slice(), comparators.as_slice())
                    && let Some(test) = self.type_is(*operator, &left, right, span)
                {
                    return test;
                }
                // A comparison of instances may call a comparison method (CLS-07).
                if let ([operator], [right]) = (operators.as_slice(), comparators.as_slice()) {
                    let right = right.clone();
                    match self.operator_comparison(*operator, left, right, span) {
                        super::operator_method::Comparison::Called(call) => return call,
                        super::operator_method::Comparison::Builtin(back, other) => {
                            let (back, other) = self.compared_tuples(*operator, back, other);
                            left = back;
                            comparators = vec![other];
                        }
                    }
                } else if std::iter::once(&left).chain(&comparators).any(|operand| {
                    matches!(&operand.ty, Type::Instance(class)
                        if class.operators.compares() || class.operators.orders())
                }) {
                    // A chain of such comparisons joins its comparisons with `and` (CLS-22).
                    return self.instance_chain(left, operators, comparators, span);
                }
                let mut previous = &left;
                for (operator, right) in operators.iter().zip(&comparators) {
                    self.compare_types(*operator, previous, right);
                    previous = right;
                }
                Self::typed(
                    TypedExprKind::Compare {
                        left: Box::new(left),
                        operators: operators.as_slice().into(),
                        comparators,
                        narrowing,
                    },
                    Type::Bool,
                    span,
                )
            }
            Expr::Named { target, value, .. } => self.named(target, value, span),
            Expr::Lambda { .. } => self.lambda(expression, super::lambda::Expected::default()),
            Expr::IfExp {
                test, body, orelse, ..
            } => self.conditional((test, body, orelse), None, span),
            Expr::Set { elements, .. } => self.set_display(elements, None, span),
            Expr::Dict { keys, values, .. } => self.dict_display(keys, values, None, span),
            Expr::ListComp { .. } | Expr::SetComp { .. } | Expr::DictComp { .. } => {
                self.comprehension(expression, None)
            }
            Expr::GeneratorExp {
                element,
                generators,
                ..
            } => self.generator_expression(element, generators, None, span),
            Expr::Tuple { elements, .. } if has_starred(elements) => self
                .fixed_spread_tuple(elements, span)
                .unwrap_or_else(|| self.spread_display(SpreadKind::Tuple, elements, None, span)),
            Expr::Tuple { elements, .. } => {
                let elements: Vec<TypedExpr> = elements
                    .iter()
                    .map(|element| self.expression(element))
                    .collect();
                let ty = Type::Tuple(elements.iter().map(|element| element.ty.clone()).collect());
                Self::typed(TypedExprKind::Tuple(elements), ty, span)
            }
            Expr::Subscript { value, index, .. } => {
                let value = self.tuple_expression(value);
                // An item of an `Any` value is read as the value's type has it (TYP-25).
                if value.ty == Type::Any {
                    return self.any_item(value, index, span);
                }
                if let Type::CData(class) = value.ty.clone() {
                    return self.cdata_item((value, &class), index, span);
                }
                // An enum class finds a member by its name (CLS-44).
                if let Some(found) = self.enum_named(&value, index, span) {
                    return found;
                }
                // A key of a `TypedDict` value gives its own type (TYP-32).
                if let Type::TypedDict(class) = value.ty.clone() {
                    return self.typed_dict_item((value, &class), index, span);
                }
                // An instance's class may define `__getitem__` (CLS-07).
                let value = match self.item_call(value, index, span) {
                    Ok(call) => return call,
                    Err(value) => value,
                };
                // An instance of a class derived from `dict` or `list` is read as it (CLS-48).
                let value = Self::built_in_view(value);
                if let Expr::Slice {
                    lower, upper, step, ..
                } = index.as_ref()
                {
                    let bounds = Bounds {
                        lower: lower.as_deref(),
                        upper: upper.as_deref(),
                        step: step.as_deref(),
                    };
                    return self.slice(value, &bounds, span);
                }
                if let Type::Tuple(items) = &value.ty {
                    let items = items.clone();
                    return self.tuple_item(value, &items, index, span);
                }
                // A slice object slices a built-in sequence as its bounds do (CLS-23).
                let typed_index = if matches!(
                    value.ty,
                    Type::Str
                        | Type::Bytes
                        | Type::Bytearray
                        | Type::List(_)
                        | Type::TupleOf(_)
                        | Type::Range
                ) {
                    let index = self.expression(index);
                    let index = self.enum_value(index);
                    if index.ty == Type::Slice {
                        return self.sliced_by_object(value, index, span);
                    }
                    Some(index)
                } else {
                    None
                };
                if let Some(item) = value.ty.sequence_item() {
                    let item = item.clone();
                    let index = typed_index.unwrap_or_else(|| self.expression(index));
                    return self.list_item_of(value, item, index, span);
                }
                if let Type::Dict(key, entry) = &value.ty {
                    let (key, entry) = (key.as_ref().clone(), entry.as_ref().clone());
                    return self.dict_item(value, &key, entry, index, span);
                }
                let index = typed_index.unwrap_or_else(|| self.expression(index));
                if value.ty == Type::Error || index.ty == Type::Error {
                    return Self::typed(
                        TypedExprKind::Constant(TypedConstant::None),
                        Type::Error,
                        span,
                    );
                }
                if matches!(value.ty, Type::Bytes | Type::Bytearray | Type::Range) {
                    let index = self.index_of(index, &value.ty);
                    return Self::typed(
                        TypedExprKind::Index {
                            value: Box::new(value),
                            index: Box::new(index),
                        },
                        Type::Int,
                        span,
                    );
                }
                // A generic alias of a module given type arguments is a typing value (TYP-18);
                // one a function or a class defines, or one held in a variable, waits for
                // TYP-22.
                if matches!(value.ty, Type::TypeAlias(_)) {
                    return self.subscripted_alias(&value, span);
                }
                if value.ty != Type::Str {
                    return self.error(
                        Diagnostic::new(
                            DiagnosticCode::error(401),
                            value.span,
                            format!("{} cannot be indexed", value.ty.with_article()),
                        )
                        .with_rule(RuleId::EXP_02),
                        span,
                    );
                }
                let index = self.index_of(index, &Type::Str);
                Self::typed(
                    TypedExprKind::Index {
                        value: Box::new(value),
                        index: Box::new(index),
                    },
                    Type::Str,
                    span,
                )
            }
            Expr::Call {
                function,
                arguments,
                keywords,
                ..
            } => self.checked_call(function, arguments, keywords, span),
            Expr::List { elements, .. } => self.list_display(elements, None, span),
            Expr::Slice { .. } => self.misplaced_slice(span),
            Expr::Attribute {
                value, attribute, ..
            } => self.attribute(value, attribute, span),
            Expr::FString { parts, .. } => self.fstring(parts, span),
            Expr::Yield { .. } | Expr::YieldFrom { .. } => self.received_value(span),
            // The subset check accepts `*value` only in a display or a target, which check it
            // themselves.
            Expr::Starred { .. } => Self::invalid_call(span),
            // The subset check refuses every other expression, and a quoted expression is
            // only read as an annotation.
            Expr::Quoted { .. } | Expr::Other { .. } => Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            ),
        }
    }

    /// Returns `test` checked where only its truth is read: a condition, or the operand of
    /// `not`, where `and` and `or` take operands of other types (EXP-09).
    pub(super) fn truth_test(&mut self, test: &Expr) -> TypedExpr {
        if let Expr::BoolOp {
            operator,
            values,
            span,
        } = test
        {
            return self.bool_operation(*operator, values, (*span, true));
        }
        self.tested_value(test)
    }

    /// Returns `test` checked as a value whose truth is tested, as an operand of `and` or `or`
    /// is.
    pub(super) fn tested_value(&mut self, test: &Expr) -> TypedExpr {
        if let Some(truth) = self.tested_part(test) {
            return truth;
        }
        let test = self.expression(test);
        self.check_truth(&test);
        test
    }

    /// Reports a value whose truth cannot be tested: a condition, `not`, `and`, `or` and
    /// `bool()` all test it (EXP-10).
    pub(super) fn check_truth(&mut self, value: &TypedExpr) {
        // An instance's truth comes from the `__bool__` or `__len__` of the object's own class,
        // which the lowering asks through its type object when a subclass may decide (CLS-24).
        if !value.ty.is_truth_testable() {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(304),
                    value.span,
                    format!("{} cannot be used as a condition", value.ty.with_article()),
                )
                .with_rule(RuleId::EXP_10),
            );
        }
    }

    /// Checks `tuple[index]`: the position is an integer literal, counted from the end when
    /// negative, inside the tuple, so the item and its type are known when compiling (DAT-08).
    fn tuple_item(
        &mut self,
        tuple: TypedExpr,
        items: &[Type],
        index: &Expr,
        span: typy_diagnostics::Span,
    ) -> TypedExpr {
        let Some(position) = literal_position(index) else {
            let index = self.expression(index);
            if index.ty.has_error() || tuple.ty.has_error() {
                return Self::typed(
                    TypedExprKind::Constant(TypedConstant::None),
                    Type::Error,
                    span,
                );
            }
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(307),
                    index.span,
                    "a tuple is indexed with an integer literal, because each item can have its own type",
                )
                .with_rule(RuleId::DAT_08)
                .with_help("write the position as a number, such as `pair[0]`"),
                span,
            );
        };
        let length = i128::try_from(items.len()).unwrap_or(i128::MAX);
        let from_start = if position < 0 {
            position + length
        } else {
            position
        };
        let Some(index_from_start) = usize::try_from(from_start)
            .ok()
            .filter(|index| *index < items.len())
        else {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(307),
                    index.span(),
                    format!(
                        "position {position} is outside {}, which has {} items",
                        tuple.ty,
                        items.len()
                    ),
                )
                .with_rule(RuleId::DAT_08),
                span,
            );
        };
        let ty = items[index_from_start].clone();
        Self::typed(
            TypedExprKind::TupleItem {
                tuple: Box::new(tuple),
                index: index_from_start,
            },
            ty,
            span,
        )
    }

    /// Returns `value` as `expected`: an `Any` value converted to the type when the program
    /// runs, which raises `TypeError` for a value of another type (TYP-25, ADR-0125), and any
    /// other value as it is, reported when its type is not `expected`.
    pub(super) fn expected(&mut self, value: TypedExpr, expected: &Type, what: &str) -> TypedExpr {
        if value.ty == Type::Any && !expected.is_open() && !expected.has_error() {
            let converted = self.converted_from_any(value, expected);
            self.expect(&converted, expected.clone(), what);
            return converted;
        }
        self.expect(&value, expected.clone(), what);
        value
    }

    /// Reports a value whose type is not `expected`.
    pub(super) fn expect(&mut self, value: &TypedExpr, expected: Type, what: &str) {
        // An `Any` value converts where the program reads it as the type it holds; one left
        // here is of a type no `Any` value converts to.
        if value.ty == Type::Any && !expected.is_open() && !expected.has_error() {
            let message = format!(
                "{what} must be {}, and an `Any` value does not convert to {expected} in TyPy",
                expected.with_article()
            );
            self.diagnostics.push(
                Diagnostic::new(DiagnosticCode::error(404), value.span, message)
                    .with_rule(RuleId::TYP_25)
                    .with_help("narrow it first, such as `if isinstance(value, int):`"),
            );
            return;
        }
        // A type that holds an error was already reported where the error arose.
        if value.ty.has_error() || value.ty.is_assignable_to(&expected) {
            return;
        }
        let rule = if expected == Type::Float && value.ty == Type::Int {
            RuleId::TYP_09
        } else {
            RuleId::TYP_01
        };
        let mut diagnostic = Diagnostic::new(
            DiagnosticCode::error(404),
            value.span,
            format!(
                "{what} must be {}, and this is {}",
                expected.with_article(),
                value.ty.with_article()
            ),
        )
        .with_rule(rule);
        if let Some(help) = self.protocol_help(&value.ty, &expected) {
            diagnostic = diagnostic.with_help(help);
        }
        if let (TypedExprKind::Constant(TypedConstant::Int(digits)), Type::Float) =
            (&value.kind, expected)
        {
            diagnostic = diagnostic.with_fix(value.span, format!("{digits}.0"));
        }
        self.diagnostics.push(diagnostic);
    }
}

/// Returns the value of an integer literal, or of a negated one, such as `2` or `-1`.
pub(super) fn literal_position(index: &Expr) -> Option<i128> {
    use typy_source::syntax::UnaryOperator;
    match index {
        Expr::Constant {
            value: Constant::Int(digits),
            ..
        } => digits.parse().ok().or(Some(i128::MAX)),
        Expr::UnaryOp {
            operator: UnaryOperator::USub,
            operand,
            ..
        } => literal_position(operand).map(|value| -value),
        _ => None,
    }
}

/// Returns true when a display has a `*value` item (EXP-17).
pub(super) fn has_starred(elements: &[Expr]) -> bool {
    elements
        .iter()
        .any(|element| matches!(element, Expr::Starred { .. }))
}

/// Returns true for a built-in collection the runtime looks through by its item kind: a list,
/// a tuple, a set, a dict, one of its views, a `str`, `bytes`, a bytearray or a range.
fn is_collection(ty: &Type) -> bool {
    matches!(
        ty,
        Type::List(_)
            | Type::TupleOf(_)
            | Type::Tuple(_)
            | Type::Set(_)
            | Type::Dict(..)
            | Type::DictView(..)
            | Type::Str
            | Type::Bytes
            | Type::Bytearray
            | Type::Range
    )
}
