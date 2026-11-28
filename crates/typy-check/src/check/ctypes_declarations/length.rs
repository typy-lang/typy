//! The length of an array in a `ctypes` declaration, which fixes a layout when the program
//! compiles: an integer literal, a name an earlier statement at module level declares `Final`
//! with such a length, or `+`, `-`, `*` and `//` of them (FFI-10). `Final` keeps the name from
//! being assigned again, so the length the layout takes is the one the program reads.

use std::collections::BTreeMap;

use typy_source::syntax::{BinaryOperator, Constant, Expr, Stmt, UnaryOperator};

/// The lengths a module's `Final` names hold, by name, in the order the module declares them.
#[derive(Default)]
pub(super) struct Lengths {
    values: BTreeMap<String, i128>,
}

impl Lengths {
    /// Records the length a statement at module level declares: `NAME: Final = length`.
    pub(super) fn note(&mut self, statement: &Stmt) {
        let Stmt::AnnAssign {
            target: Expr::Name { id, .. },
            annotation,
            value: Some(value),
            ..
        } = statement
        else {
            return;
        };
        if !is_final(annotation) {
            return;
        }
        match self.value(value) {
            Some(length) => self.values.insert(id.clone(), length),
            None => self.values.remove(id),
        };
    }

    /// Returns the value of `expression` when it is a length known when the program compiles.
    pub(super) fn value(&self, expression: &Expr) -> Option<i128> {
        match expression {
            Expr::Constant {
                value: Constant::Int(digits),
                ..
            } => digits.parse().ok(),
            Expr::Name { id, .. } => self.values.get(id).copied(),
            Expr::UnaryOp {
                operator: UnaryOperator::USub,
                operand,
                ..
            } => self.value(operand)?.checked_neg(),
            Expr::BinOp {
                left,
                operator,
                right,
                ..
            } => {
                let (left, right) = (self.value(left)?, self.value(right)?);
                match operator {
                    BinaryOperator::Add => left.checked_add(right),
                    BinaryOperator::Sub => left.checked_sub(right),
                    BinaryOperator::Mult => left.checked_mul(right),
                    BinaryOperator::FloorDiv if right != 0 => {
                        let quotient = left / right;
                        let below = left % right != 0 && (left < 0) != (right < 0);
                        Some(quotient - i128::from(below))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// Returns whether an annotation is `Final` or `Final[int]`, written alone or through a module.
fn is_final(annotation: &Expr) -> bool {
    let named = match annotation {
        Expr::Subscript { value, .. } => value.as_ref(),
        other => other,
    };
    match named {
        Expr::Name { id, .. } => id == "Final",
        Expr::Attribute { attribute, .. } => attribute.name == "Final",
        _ => false,
    }
}

#[cfg(test)]
mod tests;
