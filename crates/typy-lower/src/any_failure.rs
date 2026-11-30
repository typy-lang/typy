//! Lowers the error CPython raises for an operation on `Any` values that no type of theirs
//! defines, written from the values' types when the program runs (TYP-25, ADR-0125).

use typy_check::{AnyOperation, CollectionOperation, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::{Operation, RuntimeFunction, Terminator, TyirType};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Returns `operation` on a built-in collection an `Any` value holds, which the runtime
    /// performs by the collection's item kind, as `ty`: an object, an `int`, a `bool`, or
    /// nothing for an assignment (TYP-25, ADR-0126).
    pub(crate) fn any_collection(
        &mut self,
        operation: CollectionOperation,
        operands: &[TypedExpr],
        ty: TyirType,
        span: Span,
    ) -> Lowered {
        let lowered: Vec<Lowered> = operands
            .iter()
            .map(|operand| self.expression(operand))
            .collect();
        let arguments = lowered.iter().map(|value| value.value).collect();
        let function = match operation {
            CollectionOperation::GetItem => RuntimeFunction::AnyGetItem,
            CollectionOperation::SetItem => RuntimeFunction::AnySetItem,
            CollectionOperation::Length => RuntimeFunction::AnyLength,
            CollectionOperation::Contains => RuntimeFunction::AnyContains,
            CollectionOperation::MethodFound => RuntimeFunction::AnyMethodFound,
            CollectionOperation::Method => RuntimeFunction::AnyMethod,
            CollectionOperation::Order => RuntimeFunction::AnyOrder,
            CollectionOperation::SliceBound => RuntimeFunction::AnySliceBound,
            CollectionOperation::Binary => RuntimeFunction::AnyBinary,
            CollectionOperation::Slice => RuntimeFunction::AnySlice,
            CollectionOperation::Sum => RuntimeFunction::AnySum,
            CollectionOperation::Dict => RuntimeFunction::AnyDict,
            CollectionOperation::Reversed => RuntimeFunction::AnyReversed,
            CollectionOperation::SortKeyed => RuntimeFunction::AnySortKeyed,
            CollectionOperation::AsIterator => RuntimeFunction::AnyAsIterator,
            CollectionOperation::Call => RuntimeFunction::AnyCall,
            CollectionOperation::DeleteItem => RuntimeFunction::AnyDeleteItem,
            CollectionOperation::Merge => RuntimeFunction::AnyMerge,
            CollectionOperation::IsInstance => RuntimeFunction::AnyIsInstance,
            CollectionOperation::IsSubclass => RuntimeFunction::AnyIsSubclass,
        };
        let result = self.call_runtime(function, arguments, span);
        for value in lowered.into_iter().rev() {
            self.release(value, span);
        }
        if matches!(
            operation,
            CollectionOperation::SetItem
                | CollectionOperation::MethodFound
                | CollectionOperation::DeleteItem
        ) {
            let none = self.constant(typy_tyir::Constant::Unit, span);
            return Self::borrowed(none, ty);
        }
        if result.ty == ty {
            return result;
        }
        // The runtime gives an object, which the program holds as a value of the open type.
        let open = self.builder.push_value(
            Operation::Upcast {
                value: result.value,
                ty,
            },
            ty,
            span,
        );
        self.transfer(result, open, ty)
    }

    /// Returns an `Any` value converted to the container type `target`, held as `ty`, which
    /// the runtime reads from `shape` and the type objects of `classes` (TYP-25, ADR-0127).
    pub(crate) fn any_to_container(
        &mut self,
        (value, shape, classes): (&TypedExpr, &str, &TypedExpr),
        target: &typy_check::Type,
        ty: TyirType,
        span: Span,
    ) -> Lowered {
        let lowered = self.expression(value);
        let shape = self.string(shape, span);
        let classes = self.expression(classes);
        let result = self.call_runtime(
            RuntimeFunction::AnyToContainer,
            vec![lowered.value, shape, classes.value],
            span,
        );
        self.release(classes, span);
        self.release(lowered, span);
        self.unboxed(result, target, ty, span)
    }

    /// Returns the arguments of a call of an `Any` value bound to the parameters of
    /// `function`, a list of one object for each, which the runtime binds from the callee's
    /// description as a call that unpacks does (ADR-0128).
    pub(crate) fn any_bind(
        &mut self,
        function: typy_check::FunctionId,
        (arguments, keywords, defaults): (&TypedExpr, &TypedExpr, &TypedExpr),
        span: Span,
    ) -> Lowered {
        let text = self.call_description(function, None);
        let description = self.string(&text, span);
        let lowered: Vec<Lowered> = [arguments, keywords, defaults]
            .into_iter()
            .map(|operand| self.expression(operand))
            .collect();
        let values = std::iter::once(description)
            .chain(lowered.iter().map(|value| value.value))
            .collect();
        let bound = self.call_runtime(RuntimeFunction::AnyBind, values, span);
        for value in lowered.into_iter().rev() {
            self.release(value, span);
        }
        bound
    }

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
        let mut words = Vec::new();
        for operand in operands {
            let lowered = self.expression(operand);
            words.push(self.bits(Self::borrowed(lowered.value, lowered.ty), span));
            types.push(self.runtime_type(lowered, &operand.ty, span).value);
        }
        let (function, arguments) = match operation {
            // A class held as `Any` is named in the message (CLS-39).
            AnyOperation::Attribute(name) => {
                let name = self.string(name, span);
                (
                    RuntimeFunction::AnyAttributeError,
                    vec![types[0], words[0], name],
                )
            }
            AnyOperation::Store(name) => {
                let name = self.string(name, span);
                (RuntimeFunction::AnyStoreError, vec![types[0], name])
            }
            AnyOperation::Builtin(name) => {
                let name = self.string(name, span);
                let second = types.get(1).copied().unwrap_or(types[0]);
                (
                    RuntimeFunction::AnyBuiltinError,
                    vec![name, types[0], second],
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
