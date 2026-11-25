//! Checks the calls of the functions of `_typy`, each of its arguments by position (LIB-30).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::system::SystemFunction;
use crate::typed::{TypedExpr, TypedExprKind};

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
        let arguments = arguments
            .iter()
            .zip(&parameters)
            .enumerate()
            .map(|(position, (argument, parameter))| {
                let value = self.expression_expecting(argument, Some(parameter));
                self.expected(value, parameter, &format!("argument {}", position + 1))
            })
            .collect();
        Self::typed(
            TypedExprKind::SystemCall {
                function,
                arguments,
            },
            result,
            span,
        )
    }
}
