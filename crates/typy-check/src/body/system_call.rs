//! Checks the calls of the functions of `_typy`, each of its arguments by position (LIB-30).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::system::SystemFunction;
use crate::typed::{TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `_typy.function(arguments)`: as many arguments as it has parameters, by
    /// position, each of its parameter's type.
    pub(super) fn system_call(
        &mut self,
        function: SystemFunction,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let (parameters, result) = function.signature();
        if !keywords.is_empty() || arguments.len() != parameters.len() {
            for argument in arguments {
                self.expression(argument);
            }
            let message = format!(
                "`_typy.{}` takes {} arguments by position",
                function.name(),
                parameters.len()
            );
            return self.error(
                Diagnostic::new(DiagnosticCode::error(404), span, message)
                    .with_rule(RuleId::LIB_30),
                span,
            );
        }
        // A copy is of the type of the value it copies, which is read before it becomes an
        // `object`.
        let copying = matches!(function, SystemFunction::Copy | SystemFunction::Deepcopy);
        let mut given = None;
        let arguments = arguments
            .iter()
            .zip(&parameters)
            .enumerate()
            .map(|(position, (argument, parameter))| {
                let value = if copying && position == 0 {
                    let value = self.expression_expecting(argument, None);
                    given = Some(value.ty.clone());
                    Self::converted(value, Some(parameter))
                } else {
                    self.expression_expecting(argument, Some(parameter))
                };
                self.expected(value, parameter, &format!("argument {}", position + 1))
            })
            .collect();
        let call = TypedExprKind::SystemCall {
            function,
            arguments,
        };
        match given {
            Some(source) if Self::copies(function, &source) => self.copy_of(call, source, span),
            _ => Self::typed(call, result, span),
        }
    }

    /// Returns whether a call of `function` copies an argument of type `source`, which the
    /// copy has: `copy` and `deepcopy` of a value of a type other than `object` or `Any`.
    fn copies(function: SystemFunction, source: &Type) -> bool {
        matches!(function, SystemFunction::Copy | SystemFunction::Deepcopy)
            && !source.is_open()
            && !source.has_error()
    }

    /// Returns `call`, a copy of a value of type `source`, as a `source`. The runtime gives an
    /// object of the value's class, which lowering unboxes without a test; a type that holds a
    /// fixed tuple by value, which a tuple object holds item by item, converts as an `Any`
    /// value does, item by item (LIB-33, ADR-0152).
    fn copy_of(&mut self, call: TypedExprKind, source: Type, span: Span) -> TypedExpr {
        if !holds_tuple_by_value(&source) {
            return Self::typed(call, source, span);
        }
        let value = Self::typed(call, Type::Any, span);
        self.converted_from_any(value, &source)
    }
}

/// Returns whether a value of `ty` is a fixed tuple, or may be one: a union or an optional
/// value with a fixed tuple among its members.
fn holds_tuple_by_value(ty: &Type) -> bool {
    match ty {
        Type::Tuple(_) => true,
        Type::Optional(inner) => holds_tuple_by_value(inner),
        Type::Union(members) => members.iter().any(holds_tuple_by_value),
        _ => false,
    }
}
