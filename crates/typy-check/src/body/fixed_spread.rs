//! A tuple display that unpacks tuples of a fixed number of items, such as `("x", *pair)`:
//! a tuple of a fixed number of items with theirs spliced in among the others, as mypy types
//! it (EXP-17). Each tuple unpacked is evaluated once, in its place, and its items are read
//! from a hidden variable.

use typy_diagnostics::Span;
use typy_source::syntax::Expr;

use super::BodyChecker;
use crate::typed::{SpreadKind, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns a tuple display with `*` where `expected` is the type its context declares:
    /// such a tuple of a fixed number of items, unless the context holds its items as one
    /// type, or else a `tuple[T, ...]`.
    pub(super) fn spread_tuple_expecting(
        &mut self,
        elements: &[Expr],
        expected: Option<&Type>,
        span: Span,
    ) -> TypedExpr {
        let one_type = matches!(
            expected,
            Some(Type::TupleOf(_) | Type::Iterable(_) | Type::Abstract(_) | Type::Any)
        );
        match (!one_type)
            .then(|| self.fixed_spread_tuple(elements, span))
            .flatten()
        {
            Some(made) => made,
            None => self.spread_display(SpreadKind::Tuple, elements, expected, span),
        }
    }

    /// Returns the tuple display of `elements` as a tuple of a fixed number of items when each
    /// value it unpacks is a tuple of a fixed number of items, at least one; `None` drops
    /// what this look reported and leaves the display to `spread_display`.
    pub(super) fn fixed_spread_tuple(
        &mut self,
        elements: &[Expr],
        span: Span,
    ) -> Option<TypedExpr> {
        let reported = self.diagnostics.len();
        let before = self.assigned.clone();
        let mut checked = Vec::new();
        for element in elements {
            checked.push(match element {
                Expr::Starred { value, .. } => (true, self.tuple_expression(value)),
                other => (false, self.expression(other)),
            });
        }
        let fixed = checked.iter().all(|(unpacked, value)| {
            !unpacked || matches!(&value.ty, Type::Tuple(items) if !items.is_empty())
        });
        if !fixed {
            self.diagnostics.truncate(reported);
            self.assigned = before;
            return None;
        }
        let mut items = Vec::new();
        for (unpacked, value) in checked {
            if unpacked {
                items.extend(self.spliced(value));
            } else {
                items.push(value);
            }
        }
        let ty = Type::Tuple(items.iter().map(|item| item.ty.clone()).collect());
        Some(Self::typed(TypedExprKind::Tuple(items), ty, span))
    }

    /// Returns the items of `tuple`, a tuple of a fixed number of items: the first read as the
    /// tuple is stored in a hidden variable, the others read from the variable.
    fn spliced(&mut self, tuple: TypedExpr) -> Vec<TypedExpr> {
        let Type::Tuple(types) = tuple.ty.clone() else {
            return vec![tuple];
        };
        let (span, whole) = (tuple.span, tuple.ty.clone());
        let symbol = self.hidden_variable("unpacked", whole.clone(), span);
        let mut source = Some(Self::typed(
            TypedExprKind::Named {
                target: symbol,
                value: Box::new(tuple),
            },
            whole.clone(),
            span,
        ));
        types
            .into_iter()
            .enumerate()
            .map(|(index, ty)| {
                let read = source.take().unwrap_or_else(|| {
                    Self::typed(TypedExprKind::Local(symbol), whole.clone(), span)
                });
                Self::typed(
                    TypedExprKind::TupleItem {
                        tuple: Box::new(read),
                        index,
                    },
                    ty,
                    span,
                )
            })
            .collect()
    }
}
