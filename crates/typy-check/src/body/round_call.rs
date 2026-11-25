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
    pub(super) fn call_round(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let mut given: Vec<&Expr> = arguments.iter().collect();
        for keyword in keywords {
            match keyword.name.as_ref().map(|name| name.name.as_str()) {
                Some("ndigits") if given.len() == 1 => given.push(&keyword.value),
                name => {
                    let message = match name {
                        Some("ndigits") => "`ndigits` is given twice".to_owned(),
                        Some(other) => format!("`round` has no parameter named `{other}`"),
                        None => "`round` takes no `**` arguments".to_owned(),
                    };
                    return self.error(
                        Diagnostic::new(DiagnosticCode::error(404), keyword.span, message)
                            .with_rule(RuleId::LIB_02),
                        span,
                    );
                }
            }
        }
        let mut values: Vec<TypedExpr> = given
            .iter()
            .map(|value| {
                let value = self.expression(value);
                self.enum_value(value)
            })
            .collect();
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
                        "`round` takes 1 or 2 arguments, and {} {} given",
                        values.len(),
                        if values.len() == 1 { "is" } else { "are" }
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
