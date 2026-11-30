//! Checks `round(number)` and `round(number, ndigits)` (LIB-02).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::builtin::Builtin;
use crate::typed::{TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks a call of `round`. An `int` rounds to an `int`; a `float` rounds to an `int`
    /// without `ndigits` and to a `float` with it, as in CPython. `ndigits` may be given by
    /// position or keyword.
    /// Refuses a call of `round` with `message` at `at`.
    fn round_refused(&mut self, message: String, at: Span, span: Span) -> TypedExpr {
        self.error(
            Diagnostic::new(DiagnosticCode::error(404), at, message).with_rule(RuleId::LIB_02),
            span,
        )
    }

    pub(super) fn call_round(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // `round(number, ndigits)` takes either by keyword too, in any order, as CPython does.
        let mut number = arguments.first();
        let mut digits = arguments.get(1);
        for keyword in keywords {
            let name = keyword.name.as_ref().map(|name| name.name.as_str());
            let slot = match name {
                Some("number") => &mut number,
                Some("ndigits") => &mut digits,
                Some(other) => {
                    let message = format!("`round` has no parameter named `{other}`");
                    return self.round_refused(message, keyword.span, span);
                }
                None => {
                    let message = "`round` takes no `**` arguments".to_owned();
                    return self.round_refused(message, keyword.span, span);
                }
            };
            if slot.is_some() {
                let message = format!("`{}` is given twice", name.unwrap_or_default());
                return self.round_refused(message, keyword.span, span);
            }
            *slot = Some(&keyword.value);
        }
        let Some(number) = number else {
            let message =
                "`round` needs the number to round: CPython raises `TypeError`".to_owned();
            return self.round_refused(message, span, span);
        };
        let given: Vec<&Expr> = core::iter::once(number)
            .chain(digits)
            .chain(arguments.iter().skip(2))
            .collect();
        // `round` of an instance calls its class's `__round__`, with the digits it is given
        // (CLS-50).
        if let Some((number, digits)) = given.split_first()
            && digits.len() <= 1
        {
            let value = self.expression(number);
            if let Type::Instance(class) = &value.ty
                && self.program.method(class.id, "__round__").is_some()
            {
                let class = class.id;
                let name = typy_source::syntax::Identifier {
                    name: "__round__".to_owned(),
                    span,
                };
                let digits: Vec<Expr> = digits.iter().map(|digit| (*digit).clone()).collect();
                return self.instance_method_call(value, class, &name, &digits, &[], span);
            }
            let first = self.enum_value(value);
            let mut values = vec![first];
            for digit in digits {
                let digit = self.expression(digit);
                values.push(self.enum_value(digit));
            }
            return self.round_of(values, span);
        }
        let values: Vec<TypedExpr> = given
            .iter()
            .map(|value| {
                let value = self.expression(value);
                self.enum_value(value)
            })
            .collect();
        self.round_of(values, span)
    }

    /// Checks `round` of the values `values`, the number and the digits it is given.
    fn round_of(&mut self, mut values: Vec<TypedExpr>, span: Span) -> TypedExpr {
        // `round` of an `Any` value runs as the type it holds (TYP-25).
        if values.iter().any(|value| value.ty == Type::Any) {
            return self.any_builtin(Builtin::Round, values, &[], span);
        }
        // `round` of a `bool` is the `int` it is, with or without digits (DAT-19).
        if values.first().is_some_and(|value| value.ty == Type::Bool) {
            let value = values.remove(0);
            values.insert(0, Self::int_of_bool(value));
        }
        if !(1..=2).contains(&values.len()) {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    span,
                    format!(
                        "`round` takes 1 or 2 arguments, and {} are given",
                        values.len()
                    ),
                )
                .with_rule(RuleId::LIB_02),
                span,
            );
        }
        if values.iter().any(|value| value.ty.has_error()) {
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        }
        if values.len() > 1 {
            let digits = values.remove(1);
            let digits = self.expected(digits, &Type::Int, "`ndigits`");
            values.insert(1, digits);
        }
        let result = match (&values[0].ty, values.len()) {
            (Type::Int, _) | (Type::Float, 1) => Type::Int,
            (Type::Float, _) => Type::Float,
            (other, _) => {
                let other = other.clone();
                self.operator_error("round", &other, &other, values[0].span)
            }
        };
        Self::typed(
            TypedExprKind::Builtin {
                builtin: Builtin::Round,
                arguments: values,
            },
            result,
            span,
        )
    }
}
