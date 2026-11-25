//! The builtins that go over an `Any` value, or over items of type `Any`: `sum`, `dict` and
//! `reversed`, which the runtime performs on the objects, and `min` and `max` of several
//! values, which it orders as CPython orders them (TYP-25, ADR-0126).

use typy_diagnostics::Span;

use super::BodyChecker;
use crate::builtin::Builtin;
use crate::typed::{CollectionOperation, LoopSource, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `sum(iterable, start)` of items of type `Any`, or from an `Any` start, as an
    /// `Any` value; the start is the `int` 0 when the call gives none.
    pub(super) fn any_sum(
        &mut self,
        iterable: TypedExpr,
        start: Option<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        // The runtime adds numbers and the built-in containers, and an instance of a class
        // that defines neither method raises CPython's `TypeError`, as it would there. A
        // class's own `+` is reached only through the type switch of an operator, so `sum`
        // waits for it in a program that has one.
        let adds = self.class_candidates(|this, class| {
            ["__add__", "__radd__"]
                .iter()
                .any(|name| this.program.method(class, name).is_some())
        });
        if !adds.is_empty() {
            let subject = "`sum` of `Any` values where a class defines `__add__` or `__radd__`";
            let diagnostic = super::any_operation::planned(span, subject);
            return self.error(diagnostic, span);
        }
        let start = start.unwrap_or_else(|| {
            Self::typed(
                TypedExprKind::Constant(TypedConstant::Int("0".to_owned())),
                Type::Int,
                span,
            )
        });
        let operands = vec![
            Self::iterable_object(iterable),
            Self::converted(start, Some(&Type::Any)),
        ];
        Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Sum,
                operands,
            },
            Type::Any,
            span,
        )
    }

    /// Returns `dict(source)` of items of type `Any`: a dict of `Any` keys and values, which
    /// takes the pairs as `dict.update` takes them when the program runs.
    pub(super) fn any_dict(source: LoopSource, span: Span) -> TypedExpr {
        let iterable = Self::source_object(source, span);
        Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Dict,
                operands: vec![iterable],
            },
            Type::Dict(Box::new(Type::Any), Box::new(Type::Any)),
            span,
        )
    }

    /// Returns `reversed(value)` of an `Any` value, as the source of a loop: an iterator that
    /// gives each item, from the last, as an object.
    pub(super) fn any_reversed(value: TypedExpr, span: Span) -> LoopSource {
        let reversed = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Reversed,
                operands: vec![value],
            },
            Type::Any,
            span,
        );
        LoopSource::Items(Self::typed(
            TypedExprKind::AnyIterator(Box::new(reversed)),
            Type::Iterator(Box::new(Type::Any)),
            span,
        ))
    }

    /// Returns `min` or `max` of several values held as `Any` values: the runtime orders them
    /// as objects and gives the first of the smallest, or of the largest, as CPython does.
    pub(super) fn any_extreme(
        &mut self,
        builtin: Builtin,
        values: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        self.orders(&Type::Any, &Type::Any);
        let list = Self::typed(
            TypedExprKind::List(values),
            Type::List(Box::new(Type::Any)),
            span,
        );
        Self::typed(
            TypedExprKind::IterableBuiltin {
                builtin,
                iterable: Box::new(list),
                option: None,
            },
            Type::Any,
            span,
        )
    }

    /// Returns the values of a call of `min` or `max` as `Any` values, when one of several is
    /// one: CPython compares them as objects and returns one of them unchanged.
    pub(super) fn extreme_values(builtin: Builtin, values: Vec<TypedExpr>) -> Vec<TypedExpr> {
        let open = matches!(builtin, Builtin::Min | Builtin::Max)
            && values.len() >= 2
            && values.iter().any(|value| value.ty == Type::Any);
        if !open {
            return values;
        }
        values
            .into_iter()
            .map(|value| {
                if value.ty.has_error() {
                    value
                } else {
                    Self::converted(value, Some(&Type::Any))
                }
            })
            .collect()
    }

    /// Returns true for an `Any` value, also one the type expected at its place casts.
    pub(super) fn held_as_any(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Cast(check) => check.from_any,
            _ => value.ty == Type::Any,
        }
    }

    /// Returns the `Any` value a cast to the type expected at its place reads, or `value`.
    pub(super) fn without_cast(value: TypedExpr) -> TypedExpr {
        match value.kind {
            TypedExprKind::Cast(check) if check.from_any => check.test.value,
            kind => TypedExpr {
                kind,
                ty: value.ty,
                span: value.span,
            },
        }
    }

    /// Returns the object an iterable argument reads its items from: the `Any` value itself
    /// rather than a list of its items, so the runtime goes over it as CPython does, one item
    /// at a time.
    fn iterable_object(iterable: TypedExpr) -> TypedExpr {
        match iterable.kind {
            TypedExprKind::ListOf(source) => Self::source_object(*source, iterable.span),
            kind => Self::converted(
                TypedExpr {
                    kind,
                    ty: iterable.ty,
                    span: iterable.span,
                },
                Some(&Type::Any),
            ),
        }
    }

    /// Returns the object a loop source of `Any` items reads: the `Any` value, or the list,
    /// iterator or generator that gives the items. A source of another kind, such as
    /// `enumerate`, is read into a list first.
    fn source_object(source: LoopSource, span: Span) -> TypedExpr {
        match source {
            LoopSource::Items(items) => match items.kind {
                TypedExprKind::AnyIterator(value) => *value,
                kind => Self::converted(
                    TypedExpr {
                        kind,
                        ty: items.ty,
                        span: items.span,
                    },
                    Some(&Type::Any),
                ),
            },
            other => {
                let list = Self::typed(
                    TypedExprKind::ListOf(Box::new(other)),
                    Type::List(Box::new(Type::Any)),
                    span,
                );
                Self::converted(list, Some(&Type::Any))
            }
        }
    }
}
