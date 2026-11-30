//! Checks `int.from_bytes` and `count` and `index` of a fixed tuple (LIB-37).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::builtin::Builtin;
use crate::method::Method;
use crate::typed::{TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `int.from_bytes(data, byteorder, signed=...)` as the method the lowering calls
    /// on `data`: a `bytes` or a bytearray as it is, and a list or tuple of `int`s as the
    /// `bytes` it makes, as CPython reads it.
    pub(super) fn call_from_bytes(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let Some((first, rest)) = arguments.split_first() else {
            for keyword in keywords {
                self.expression(&keyword.value);
            }
            let diagnostic = Diagnostic::new(
                DiagnosticCode::error(404),
                span,
                "from_bytes() missing required argument 'bytes' (pos 1): CPython raises \
                 `TypeError`",
            )
            .with_rule(RuleId::LIB_37);
            return self.error(diagnostic, span);
        };
        let data = self.expression(first);
        let data = match &data.ty {
            Type::Bytes | Type::Error => data,
            // A bytearray is read through the `bytes` it holds now.
            Type::Bytearray => Self::bytes_of(data),
            Type::List(item) if **item == Type::Int => Self::bytes_of(data),
            _ => {
                let ints = Type::TupleOf(Box::new(Type::Int));
                let converted = Self::converted(data, Some(&ints));
                if converted.ty == ints {
                    Self::bytes_of(converted)
                } else {
                    for argument in rest
                        .iter()
                        .chain(keywords.iter().map(|keyword| &keyword.value))
                    {
                        self.expression(argument);
                    }
                    let diagnostic = Diagnostic::new(
                        DiagnosticCode::error(404),
                        converted.span,
                        format!(
                            "`bytes` of `int.from_bytes` must be a `bytes`, a bytearray or a \
                             list of `int`s, and this is {}",
                            converted.ty.with_article()
                        ),
                    )
                    .with_rule(RuleId::LIB_37);
                    return self.error(diagnostic, span);
                }
            }
        };
        self.bound_method(data, Method::IntFromBytes, (rest, keywords), span)
    }

    /// Returns `bytes(values)` of a list or `tuple[int, ...]` of `int`s.
    fn bytes_of(values: TypedExpr) -> TypedExpr {
        let span = values.span;
        Self::typed(
            TypedExprKind::Builtin {
                builtin: Builtin::Bytes,
                arguments: vec![values],
            },
            Type::Bytes,
            span,
        )
    }

    /// Returns a fixed tuple whose items have one type as a `tuple[T, ...]` for `count` and
    /// `index`, which CPython gives every tuple; any other receiver as it is.
    pub(super) fn tuple_receiver(receiver: TypedExpr, name: &str) -> TypedExpr {
        let Type::Tuple(items) = &receiver.ty else {
            return receiver;
        };
        let Some(first) = items.first() else {
            return receiver;
        };
        if !matches!(name, "count" | "index") || items.iter().any(|item| item != first) {
            return receiver;
        }
        let of = Type::TupleOf(Box::new(first.clone()));
        Self::converted(receiver, Some(&of))
    }
}
