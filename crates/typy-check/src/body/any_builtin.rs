//! Builtins given an `Any` argument: the call is checked once for each type the first `Any`
//! argument may hold, with that argument read as the type, and any other type raises the
//! `TypeError` CPython raises for the builtin (TYP-25, ADR-0125).

use typy_diagnostics::Span;
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use super::any_operation::{Checked, Fallback, Operands, Operation};
use crate::builtin::Builtin;
use crate::typed::{AnyOperation, CollectionOperation, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `builtin(values, keywords)` of values one of which is an `Any` value: each value
    /// is evaluated once, in order, then the call runs as the first `Any` value's type takes
    /// it.
    pub(super) fn any_builtin(
        &mut self,
        builtin: Builtin,
        values: Vec<TypedExpr>,
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let first = values
            .iter()
            .position(|value| value.ty == Type::Any)
            .unwrap_or(0);
        // A wrong type at the `Any` argument's own place says the type does not take it.
        let places = [values.get(first).map_or(span, |value| value.span)];
        let held: Vec<_> = values.into_iter().map(|value| self.held(value)).collect();
        let written = Expr::Call {
            function: Box::new(Expr::Name {
                id: builtin.name().to_owned(),
                span,
            }),
            arguments: held.iter().map(|value| value.name.clone()).collect(),
            keywords: keywords.to_vec(),
            span,
        };
        let methods = special_methods(builtin);
        let candidates = self.candidates(|this, class| {
            methods
                .iter()
                .any(|method| this.program.method(class, method).is_some())
        });
        let operands = Operands {
            reads: held.iter().map(super::any_operation::Held::read).collect(),
            split: held[first].symbol,
            stores: held.into_iter().map(|value| value.store).collect(),
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Failure(AnyOperation::Builtin(builtin.name())),
            result: result(builtin),
        };
        self.dispatched(operands, candidates, &operation, span)
    }
}

impl BodyChecker<'_> {
    /// Returns an `Any` value read as an integer, as CPython reads a bound of `range` through
    /// `__index__`: an `int` as it is and a `bool` as 0 or 1. Any other type raises the
    /// `TypeError` of `failure`, such as `'str' object cannot be interpreted as an integer`.
    pub(super) fn any_index(&mut self, value: TypedExpr, failure: &'static str) -> TypedExpr {
        let span = value.span;
        let places = [span];
        let held = self.held(value);
        let written = Expr::Call {
            function: Box::new(Expr::Name {
                id: "int".to_owned(),
                span,
            }),
            arguments: vec![held.name.clone()],
            keywords: Vec::new(),
            span,
        };
        let candidates = [Type::Bool, Type::Int]
            .into_iter()
            .filter_map(|candidate| {
                super::any_operation::candidate_test(&candidate).map(|test| (candidate, test))
            })
            .collect();
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Failure(AnyOperation::Builtin(failure)),
            result: Type::Int,
        };
        self.dispatched(held.alone(), candidates, &operation, span)
    }
}

impl BodyChecker<'_> {
    /// Returns `index`, an index of a value of `container`, read as an `int`: an `Any` value
    /// through `__index__`, with the `TypeError` CPython raises for an index of another type,
    /// such as `list indices must be integers or slices, not str`.
    pub(super) fn index_of(&mut self, index: TypedExpr, container: &Type) -> TypedExpr {
        if index.ty != Type::Any {
            self.expect(&index, Type::Int, "an index");
            return index;
        }
        let failure = match container {
            Type::Str => "str index",
            Type::Bytes => "bytes index",
            Type::Bytearray => "bytearray index",
            Type::Range => "range index",
            Type::Tuple(_) | Type::TupleOf(_) => "tuple index",
            _ => "list index",
        };
        self.any_index(index, failure)
    }

    /// Returns `bound`, a bound of a slice, read as an `int | None`: an `Any` value is read
    /// when the program runs, as CPython reads a bound, `None` as a missing one.
    pub(super) fn slice_bound(&mut self, bound: TypedExpr) -> TypedExpr {
        if bound.ty != Type::Any {
            self.expect(&bound, Type::optional(Type::Int), "a slice bound");
            return bound;
        }
        let span = bound.span;
        Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::SliceBound,
                operands: vec![bound],
            },
            Type::optional(Type::Int),
            span,
        )
    }
}

/// Returns true for a builtin that runs as the type its `Any` argument holds.
pub(super) const fn dispatches(builtin: Builtin) -> bool {
    matches!(
        builtin,
        Builtin::Abs
            | Builtin::Int
            | Builtin::Float
            | Builtin::Round
            | Builtin::Divmod
            | Builtin::Ord
    )
}

/// Returns true for a builtin that reads its arguments as integers through `__index__`, so an
/// `Any` argument is read as one before the call is checked.
pub(super) const fn takes_index(builtin: Builtin) -> bool {
    matches!(
        builtin,
        Builtin::Chr | Builtin::Hex | Builtin::Oct | Builtin::Bin | Builtin::Range
    )
}

/// Returns the special methods through which a class takes part in `builtin`.
const fn special_methods(builtin: Builtin) -> &'static [&'static str] {
    match builtin {
        Builtin::Abs => &["__abs__"],
        Builtin::Int => &["__int__", "__index__"],
        Builtin::Float => &["__float__", "__index__"],
        Builtin::Round => &["__round__"],
        Builtin::Divmod => &["__divmod__", "__rdivmod__"],
        _ => &[],
    }
}

/// Returns the type of `builtin`'s result whatever type its argument holds: `int()` gives an
/// `int`, and a builtin whose result follows the argument's type gives an `Any` value.
const fn result(builtin: Builtin) -> Type {
    match builtin {
        Builtin::Int | Builtin::Ord => Type::Int,
        Builtin::Float => Type::Float,
        _ => Type::Any,
    }
}
