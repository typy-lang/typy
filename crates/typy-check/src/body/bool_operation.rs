//! Checks `and` and `or`, which test their operands in turn and give the one that decided
//! (EXP-09, TYP-13, TYP-38).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{BoolOperator, Expr};

use super::BodyChecker;
use crate::typed::{TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `left and right`, or `left or right`, with any number of operands. The result
    /// has the type of the first operand, which `or` holds without `None` when its last
    /// operand is not optional, as mypy types it: an operand that is `None` fails the test.
    /// Where only its truth is read, `truth_only`, operands of other types are each tested
    /// for their truth in turn, as CPython tests them (EXP-09).
    pub(super) fn bool_operation(
        &mut self,
        operator: BoolOperator,
        values: &[Expr],
        (span, truth_only): (Span, bool),
    ) -> TypedExpr {
        // Each operand is read only when the ones before it held for `and`, or failed for
        // `or`, so it is checked with what that shows (TYP-13).
        let outer = self.assigned.clone();
        let mut typed: Vec<TypedExpr> = Vec::with_capacity(values.len());
        for value in values {
            let value = match typed.first() {
                // An empty display after an optional operand, as in `items or []`, is built
                // as the value the optional holds.
                Some(first) if operator == BoolOperator::Or && is_display(value) => {
                    let expected = first.ty.without_none();
                    let value = self.expression_expecting(value, Some(&expected));
                    self.check_truth(&value);
                    value
                }
                _ if truth_only => self.truth_test(value),
                _ => self.tested_value(value),
            };
            let (holds, fails) = self.test_facts(&value);
            self.add_facts(if operator == BoolOperator::And {
                holds
            } else {
                fails
            });
            typed.push(value);
        }
        self.assigned = outer;
        let ty = result_type(operator, &typed);
        let last = typed.len() - 1;
        let mismatch = typed.iter().enumerate().find(|(position, value)| {
            let held = if *position < last && ty != typed[0].ty {
                value.ty.without_none()
            } else {
                value.ty.clone()
            };
            !held.is_assignable_to(&ty)
        });
        // Where only the result's truth is read, each operand gives its own truth (EXP-09).
        if mismatch.is_some() && truth_only {
            let truths = typed.into_iter().map(Self::truth_of).collect();
            return Self::typed(
                TypedExprKind::BoolOp {
                    operator,
                    values: truths,
                },
                Type::Bool,
                span,
            );
        }
        if let Some((_, other)) = mismatch {
            let word = if operator == BoolOperator::And {
                "and"
            } else {
                "or"
            };
            let diagnostic = Diagnostic::new(
                DiagnosticCode::error(303),
                other.span,
                format!(
                    "the operands of `{word}` must have one type; they are {} and {}",
                    typed[0].ty, other.ty
                ),
            )
            .with_rule(RuleId::EXP_09);
            return self.error(diagnostic, span);
        }
        // An operand that is not of an open result type is held as it, boxed (TYP-25).
        let typed = if ty.is_open() {
            typed
                .into_iter()
                .map(|value| Self::converted(value, Some(&ty)))
                .collect()
        } else {
            typed
        };
        Self::typed(
            TypedExprKind::BoolOp {
                operator,
                values: typed,
            },
            ty,
            span,
        )
    }
}

impl BodyChecker<'_> {
    /// Returns `value` as the `bool` its truth gives, as `bool(value)` does.
    fn truth_of(value: TypedExpr) -> TypedExpr {
        if value.ty == Type::Bool || value.ty.has_error() {
            return value;
        }
        let span = value.span;
        Self::typed(
            TypedExprKind::Builtin {
                builtin: crate::builtin::Builtin::Bool,
                arguments: vec![value],
            },
            Type::Bool,
            span,
        )
    }
}

/// Returns true for a list, dict or set display, whose type may come from what is expected.
fn is_display(value: &Expr) -> bool {
    matches!(
        value,
        Expr::List { .. } | Expr::Dict { .. } | Expr::Set { .. }
    )
}

/// Returns the type of an `and` or `or` of `values`: `Any` when one is an `Any` value, else
/// the first operand's type, without `None` for an `or` whose operands before the last are
/// each optional or never `None` and whose last operand is never `None` (TYP-38).
fn result_type(operator: BoolOperator, values: &[TypedExpr]) -> Type {
    // The operand that decides may be an `Any` value, which the result holds as it is
    // (TYP-25).
    if values.iter().any(|value| value.ty == Type::Any) {
        return Type::Any;
    }
    let first = values[0].ty.clone();
    // The parser gives `and` and `or` two operands or more.
    let (last, before) = (&values[values.len() - 1], &values[..values.len() - 1]);
    let never_none = |ty: &Type| !matches!(ty, Type::Optional(_) | Type::NoneType | Type::Error);
    let drops_none = operator == BoolOperator::Or
        && matches!(first, Type::Optional(_))
        && never_none(&last.ty)
        && before
            .iter()
            .all(|value| !matches!(value.ty, Type::NoneType | Type::Error));
    if drops_none {
        first.without_none()
    } else {
        first
    }
}
