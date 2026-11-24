//! Methods of the built-in collections an `Any` value holds: a call the value's type may
//! define is checked for each candidate type, and a list, a tuple, a dict or a set takes it
//! through the runtime, which converts each argument to the collection's item kind (TYP-25,
//! ADR-0126).

use typy_diagnostics::Span;
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use super::any_operation::Held;
use crate::typed::{CollectionOperation, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The names of the methods of a list, a tuple, a dict or a set that the runtime calls for an
/// `Any` value; a name no candidate type defines raises CPython's `AttributeError` there.
pub(super) const COLLECTION_METHODS: [&str; 30] = [
    "add",
    "append",
    "clear",
    "copy",
    "count",
    "difference",
    "difference_update",
    "discard",
    "extend",
    "get",
    "index",
    "insert",
    "intersection",
    "intersection_update",
    "isdisjoint",
    "issubset",
    "issuperset",
    "items",
    "keys",
    "pop",
    "popitem",
    "remove",
    "reverse",
    "setdefault",
    "sort",
    "symmetric_difference",
    "symmetric_difference_update",
    "union",
    "update",
    "values",
];

impl BodyChecker<'_> {
    /// Returns the call of the method `name` of the collection `receiver` holds, through the
    /// runtime: the method is looked up first, then the arguments are evaluated, each as an
    /// `Any` value, as CPython evaluates them. `None`, with the error, for a call TyPy does not
    /// pass through `Any`.
    pub(super) fn collection_method(
        &mut self,
        receiver: &Held,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let unpacked = arguments
            .iter()
            .any(|argument| matches!(argument, Expr::Starred { .. }))
            || keywords.iter().any(|keyword| keyword.name.is_none());
        let keyed = name.name == "sort"
            && keywords.iter().any(|keyword| {
                keyword
                    .name
                    .as_ref()
                    .is_some_and(|named| named.name == "key")
            });
        if unpacked || keyed {
            // The call reports its own error, which the check of unpacked calls keeps.
            self.unpacking_calls.push(span);
            let subject = if unpacked {
                "unpacking arguments into a method of an `Any` value"
            } else {
                "a key function of `sort` through an `Any` value"
            };
            self.diagnostics
                .push(super::any_operation::planned(span, subject));
            return None;
        }
        let text = |value: &str| {
            Self::typed(
                TypedExprKind::Constant(TypedConstant::Str(value.to_owned())),
                Type::Str,
                span,
            )
        };
        let found = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::MethodFound,
                operands: vec![text(&name.name), receiver.read()],
            },
            Type::NoneType,
            span,
        );
        let values = arguments
            .iter()
            .map(|argument| {
                let value = self.expression(argument);
                Self::converted(value, Some(&Type::Any))
            })
            .collect();
        let listed = Self::typed(
            TypedExprKind::List(values),
            Type::List(Box::new(Type::Any)),
            span,
        );
        let (keys, entries) = keywords
            .iter()
            .map(|keyword| {
                let key = keyword
                    .name
                    .as_ref()
                    .map_or("", |identifier| identifier.name.as_str());
                let value = self.expression(&keyword.value);
                (text(key), Self::converted(value, Some(&Type::Any)))
            })
            .unzip();
        let named = Self::typed(
            TypedExprKind::Dict {
                keys,
                values: entries,
            },
            Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
            span,
        );
        let called = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Method,
                operands: vec![text(&name.name), receiver.read(), listed, named],
            },
            Type::Any,
            span,
        );
        Some(Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(found),
                then: Box::new(called),
            },
            Type::Any,
            span,
        ))
    }
}
