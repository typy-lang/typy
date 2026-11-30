//! A chain of comparisons with an operand that holds a union, such as `0 < count <= limit` of
//! an `int | str` `count` (TYP-14): the chain is read as its comparisons joined by `and`, as
//! CPython runs it, and each comparison is checked for each member of the union. A middle
//! operand is read by two comparisons, so only a name or a constant, which gives the same
//! value read twice, is one.

use typy_source::syntax::{BoolOperator, Expr};

use super::BodyChecker;
use crate::typed::TypedExpr;

impl BodyChecker<'_> {
    /// Returns a chain of two comparisons or more, one of whose operands is a variable that
    /// holds a union, checked as its comparisons joined by `and`; `None` for any other
    /// expression, or a chain with a middle operand that is no name or constant.
    pub(super) fn union_chain(&mut self, expression: &Expr) -> Option<TypedExpr> {
        let Expr::Compare {
            left,
            operators,
            comparators,
            span,
        } = expression
        else {
            return None;
        };
        let (_, middle) = comparators.split_last()?;
        if operators.len() < 2
            || !std::iter::once(left.as_ref())
                .chain(comparators)
                .any(|operand| self.union_operand(operand).is_some())
            || !middle
                .iter()
                .all(|operand| matches!(operand, Expr::Name { .. } | Expr::Constant { .. }))
        {
            return None;
        }
        let mut values = Vec::new();
        let mut previous = left.as_ref();
        for (operator, right) in operators.iter().zip(comparators) {
            values.push(Expr::Compare {
                left: Box::new(previous.clone()),
                operators: vec![*operator],
                comparators: vec![right.clone()],
                span: *span,
            });
            previous = right;
        }
        Some(self.expression(&Expr::BoolOp {
            operator: BoolOperator::And,
            values,
            span: *span,
        }))
    }
}
