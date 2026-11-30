//! Checks calls of `divmod`, `pow`, `bin`, `hex`, `oct` and `format` (LIB-28).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{BinaryOperator, Expr, Keyword};

use super::BodyChecker;
use crate::builtin::Builtin;
use crate::typed::{TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks a call of one of the builtins of LIB-28 other than `bytearray`.
    pub(super) fn call_number_builtin(
        &mut self,
        builtin: Builtin,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if builtin == Builtin::Pow {
            return self.call_pow(arguments, keywords, span);
        }
        if let Some(keyword) = keywords.first() {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    keyword.span,
                    format!(
                        "{}() takes no keyword arguments: CPython raises `TypeError`",
                        builtin.name()
                    ),
                )
                .with_rule(RuleId::LIB_28),
                span,
            );
        }
        let allowed = match builtin {
            Builtin::Divmod => 2..=2,
            Builtin::Format => 1..=2,
            _ => 1..=1,
        };
        let values: Vec<TypedExpr> = arguments
            .iter()
            .map(|argument| {
                let value = self.expression(argument);
                // A member of a mixin formats as the text `str()` gives it (CLS-47).
                if builtin == Builtin::Format && self.enum_mixed(&value) {
                    let span = value.span;
                    return Self::typed(
                        TypedExprKind::Builtin {
                            builtin: Builtin::Str,
                            arguments: vec![value],
                        },
                        Type::Str,
                        span,
                    );
                }
                // A member of an `IntEnum` is its value here (CLS-44).
                self.enum_value(value)
            })
            .collect();
        if !self.arity(builtin, values.len(), allowed, span) {
            return Self::invalid_call(span);
        }
        if values.iter().any(|value| value.ty.has_error()) {
            return Self::invalid_call(span);
        }
        // An `Any` argument of `bin`, `hex` and `oct` is read through `__index__`, `format` of
        // an `Any` value formats it by its type when the program runs, and `divmod` runs as the
        // type its `Any` argument holds (TYP-25).
        let values: Vec<TypedExpr> = if super::any_builtin::takes_index(builtin) {
            values
                .into_iter()
                .map(|value| {
                    if value.ty == Type::Any {
                        self.any_index(value, builtin.name())
                    } else {
                        value
                    }
                })
                .collect()
        } else {
            values
        };
        let formats_any =
            builtin == Builtin::Format && values.first().is_some_and(|value| value.ty == Type::Any);
        if !formats_any && values.iter().any(|value| value.ty == Type::Any) {
            return self.any_builtin(builtin, values, keywords, span);
        }
        match builtin {
            Builtin::Divmod => self.divmod(values, span),
            Builtin::Format => self.format(values, span),
            _ => self.in_base(builtin, values, span),
        }
    }

    /// `divmod(a, b)` of two numbers: a tuple of `a // b` and `a % b`, of `int`s when both are
    /// integers and of `float`s otherwise.
    fn divmod(&mut self, values: Vec<TypedExpr>, span: Span) -> TypedExpr {
        let values: Vec<TypedExpr> = values.into_iter().map(Self::int_of_bool).collect();
        // `divmod` of an instance calls `__divmod__` of the first operand's class or
        // `__rdivmod__` of the second's, as an operator calls its methods (CLS-50).
        if values
            .iter()
            .any(|value| matches!(value.ty, Type::Instance(_)))
            && let Some(call) = self.operator_method_call(
                ("__divmod__", "__rdivmod__"),
                &values[0],
                &values[1],
                crate::typed::OperatorKind::Arithmetic("divmod()"),
                span,
            )
        {
            return call;
        }
        let item = match (&values[0].ty, &values[1].ty) {
            (Type::Int, Type::Int) => Type::Int,
            (Type::Int | Type::Float, Type::Int | Type::Float) => Type::Float,
            (left, right) => {
                let (left, right) = (left.clone(), right.clone());
                return self.operator_result_error("divmod", &left, &right, values[0].span, span);
            }
        };
        Self::typed(
            TypedExprKind::Builtin {
                builtin: Builtin::Divmod,
                arguments: values,
            },
            Type::Tuple(vec![item.clone(), item]),
            span,
        )
    }

    /// `bin`, `hex` or `oct` of an `int` or a `bool`: its digits with the prefix `0b`, `0x`
    /// or `0o`.
    fn in_base(&mut self, builtin: Builtin, values: Vec<TypedExpr>, span: Span) -> TypedExpr {
        if !matches!(values[0].ty, Type::Int | Type::Bool) {
            self.expect(
                &values[0],
                Type::Int,
                &format!("the argument of `{}`", builtin.name()),
            );
        }
        Self::typed(
            TypedExprKind::Builtin {
                builtin,
                arguments: values,
            },
            Type::Str,
            span,
        )
    }

    /// `format(value, spec)`: the value formatted as an f-string's field `{value:spec}`
    /// formats it.
    fn format(&mut self, values: Vec<TypedExpr>, span: Span) -> TypedExpr {
        let mut values = values;
        if values.len() > 1 {
            let spec = values.remove(1);
            let spec = self.expected(spec, &Type::Str, "the format specification of `format`");
            values.insert(1, spec);
        }
        Self::typed(
            TypedExprKind::Builtin {
                builtin: Builtin::Format,
                arguments: values,
            },
            Type::Str,
            span,
        )
    }

    /// `pow(base, exp)` is `base ** exp`, checked by the rules of `**` (EXP-04), and
    /// `pow(base, exp, mod)` of three `int`s is `base ** exp % mod`, computed without the
    /// power, an `int` for any exponent.
    fn call_pow(&mut self, arguments: &[Expr], keywords: &[Keyword], span: Span) -> TypedExpr {
        let mut given: Vec<Option<&Expr>> = arguments.iter().map(Some).collect();
        for keyword in keywords {
            let position = match keyword.name.as_ref().map(|name| name.name.as_str()) {
                Some("base") => 0,
                Some("exp") => 1,
                Some("mod") => 2,
                Some(other) => {
                    return self.pow_error(
                        keyword.span,
                        &format!("pow() got an unexpected keyword argument '{other}'"),
                        span,
                    );
                }
                None => {
                    return self.pow_error(keyword.span, "`pow` takes no `**` arguments", span);
                }
            };
            if given.len() <= position {
                given.resize(position + 1, None);
            }
            if given[position].is_some() {
                return self.pow_error(
                    keyword.span,
                    &format!(
                        "argument for pow() given by name ('{}') and position ({})",
                        ["base", "exp", "mod"][position],
                        position + 1
                    ),
                    span,
                );
            }
            given[position] = Some(&keyword.value);
        }
        // `mod=None` is no modulus.
        if let Some(Some(Expr::Constant {
            value: typy_source::syntax::Constant::None,
            ..
        })) = given.get(2)
        {
            given.truncate(2);
        }
        if let Some(missing) =
            (0..2).find(|position| given.get(*position).is_none_or(Option::is_none))
        {
            return self.pow_error(
                span,
                &format!(
                    "pow() missing required argument '{}' (pos {})",
                    ["base", "exp"][missing],
                    missing + 1
                ),
                span,
            );
        }
        // The base and the exponent are given, and a keyword fills the position it names, so
        // no position is left empty.
        let given: Vec<&Expr> = given.into_iter().flatten().collect();
        if !self.arity(Builtin::Pow, given.len(), 2..=3, span) {
            return Self::invalid_call(span);
        }
        if let [base, exponent] = given.as_slice() {
            let power = Expr::BinOp {
                left: Box::new((*base).clone()),
                operator: BinaryOperator::Pow,
                right: Box::new((*exponent).clone()),
                span,
            };
            return self.expression(&power);
        }
        let values: Vec<TypedExpr> = given
            .iter()
            .map(|value| Self::int_of_bool(self.expression(value)))
            .collect();
        if values.iter().any(|value| value.ty.has_error()) {
            return Self::invalid_call(span);
        }
        let values: Vec<TypedExpr> = values
            .into_iter()
            .zip(["base", "exponent", "modulus"])
            .map(|(value, what)| {
                self.expected(
                    value,
                    &Type::Int,
                    &format!("the {what} of a `pow` with a modulus"),
                )
            })
            .collect();
        Self::typed(
            TypedExprKind::Builtin {
                builtin: Builtin::Pow,
                arguments: values,
            },
            Type::Int,
            span,
        )
    }

    /// Reports CPython's `TypeError` for a call of `pow` with its message.
    fn pow_error(&mut self, at: Span, message: &str, span: Span) -> TypedExpr {
        self.error(
            Diagnostic::new(
                DiagnosticCode::error(404),
                at,
                format!("{message}: CPython raises `TypeError`"),
            )
            .with_rule(RuleId::LIB_28),
            span,
        )
    }

    /// Reports E0401 for `name` of two operand types it does not take, and returns the call
    /// typed as an error.
    fn operator_result_error(
        &mut self,
        name: &str,
        left: &Type,
        right: &Type,
        at: Span,
        span: Span,
    ) -> TypedExpr {
        let ty = self.operator_error(name, left, right, at);
        Self::typed(TypedExprKind::Constant(TypedConstant::None), ty, span)
    }
}
