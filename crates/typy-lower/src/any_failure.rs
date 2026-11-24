//! Lowers the error CPython raises for an operation on `Any` values that no type of theirs
//! defines, written from the values' types when the program runs (TYP-25, ADR-0125).

use typy_check::{AnyOperation, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::{RuntimeFunction, Terminator, TyirType};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Raises the error of `operation` on `operands` where a value of `ty` stands. No path goes
    /// on from it, so the value given after it is a zero value no code reads.
    pub(crate) fn any_failure(
        &mut self,
        operation: &AnyOperation,
        operands: &[TypedExpr],
        ty: TyirType,
        span: Span,
    ) -> Lowered {
        let mut types = Vec::new();
        for operand in operands {
            let lowered = self.expression(operand);
            types.push(self.runtime_type(lowered, &operand.ty, span).value);
        }
        let (function, arguments) = match operation {
            AnyOperation::Attribute(name) => {
                let name = self.string(name, span);
                (RuntimeFunction::AnyAttributeError, vec![types[0], name])
            }
            AnyOperation::Store(name) => {
                let name = self.string(name, span);
                (RuntimeFunction::AnyStoreError, vec![types[0], name])
            }
            AnyOperation::Binary(symbol) => {
                let symbol = self.string(symbol, span);
                (
                    RuntimeFunction::AnyOperandsError,
                    vec![symbol, types[0], types[1]],
                )
            }
            AnyOperation::Ordering(symbol) => {
                let symbol = self.string(symbol, span);
                (
                    RuntimeFunction::OrderingUnsupported,
                    vec![symbol, types[0], types[1]],
                )
            }
            AnyOperation::Unary(symbol) => {
                let symbol = self.string(symbol, span);
                (RuntimeFunction::AnyUnaryError, vec![symbol, types[0]])
            }
        };
        self.call_runtime(function, arguments, span);
        self.builder.terminate(Terminator::Unreachable);
        let after = self.builder.create_block();
        self.builder.switch_to(after);
        Self::borrowed(self.zero_value(ty, span), ty)
    }
}
