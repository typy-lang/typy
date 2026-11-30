//! Lowers the methods of `int` and `float` that read or make their bits, and
//! `int.from_bytes` called on its bytes (LIB-37).

use typy_check::Method;
use typy_diagnostics::Span;
use typy_tyir::{Constant, RuntimeFunction, TyirType, ValueId};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Calls a method of an `int` or a `float` with its arguments in parameter order, a
    /// parameter left out given Python's default.
    pub(crate) fn number_method(
        &mut self,
        receiver: Lowered,
        method: Method,
        given: &[Option<Lowered>],
        result: TyirType,
        span: Span,
    ) -> Lowered {
        match method {
            Method::IntBitLength | Method::IntBitCount => {
                let function = if method == Method::IntBitLength {
                    RuntimeFunction::IntBitLength
                } else {
                    RuntimeFunction::IntBitCount
                };
                self.call_runtime(function, vec![receiver.value], span)
            }
            Method::IntToBytes => {
                let length = self.given_or(given, 0, |this| this.int_constant(1, span));
                let byteorder = self.given_or(given, 1, |this| this.string("big", span));
                let signed =
                    self.given_or(given, 2, |this| this.constant(Constant::Bool(false), span));
                self.call_runtime(
                    RuntimeFunction::IntToBytes,
                    vec![receiver.value, length, byteorder, signed],
                    span,
                )
            }
            Method::IntAsIntegerRatio => {
                let one = self.int_constant(1, span);
                let one = Self::borrowed(one, TyirType::Int);
                self.make_tuple(result, vec![receiver, one], span)
            }
            Method::FloatAsIntegerRatio => {
                let parts = (0..2)
                    .map(|part| {
                        let part = self.int_constant(part, span);
                        self.call_runtime(
                            RuntimeFunction::FloatRatio,
                            vec![receiver.value, part],
                            span,
                        )
                    })
                    .collect();
                self.make_tuple(result, parts, span)
            }
            Method::FloatIsInteger => {
                self.call_runtime(RuntimeFunction::FloatIsInteger, vec![receiver.value], span)
            }
            _ => unreachable!("the checker gives an `int` or a `float` only these methods"),
        }
    }

    /// Calls `int.from_bytes(bytes, byteorder='big', *, signed=False)` on `bytes`.
    pub(crate) fn int_from_bytes(
        &mut self,
        bytes: ValueId,
        given: &[Option<Lowered>],
        span: Span,
    ) -> Lowered {
        let byteorder = self.given_or(given, 0, |this| this.string("big", span));
        let signed = self.given_or(given, 1, |this| this.constant(Constant::Bool(false), span));
        self.call_runtime(
            RuntimeFunction::IntFromBytes,
            vec![bytes, byteorder, signed],
            span,
        )
    }

    /// Returns the argument given for the parameter at `index`, or the default `make` gives.
    fn given_or(
        &mut self,
        given: &[Option<Lowered>],
        index: usize,
        make: impl FnOnce(&mut Self) -> ValueId,
    ) -> ValueId {
        match given.get(index).copied().flatten() {
            Some(argument) => argument.value,
            None => make(self),
        }
    }

    /// Returns the `int` constant `value`.
    fn int_constant(&mut self, value: i64, span: Span) -> ValueId {
        self.constant(Constant::Int(value.to_string()), span)
    }
}
