//! Turns an ordering into the result of a comparison, numbered as TyIR's `Comparison::code`.

use core::cmp::Ordering;

use crate::word::inline_value;

/// Returns whether `ordering` satisfies the comparison whose code is the tagged `int` `comparison`: 0 `==`, 1 `!=`, 2 `<`, 3 `<=`, 4 `>`, 5 `>=`.
pub(crate) fn holds(ordering: Ordering, comparison: i64) -> bool {
    match inline_value(comparison) {
        0 => ordering.is_eq(),
        1 => ordering.is_ne(),
        2 => ordering.is_lt(),
        3 => ordering.is_le(),
        4 => ordering.is_gt(),
        _ => ordering.is_ge(),
    }
}

/// Returns the code of the comparison with its operands swapped: `<` for `>`, `<=` for `>=`,
/// and `==` and `!=` as they are, as tagged `int` words.
pub(crate) fn reflected(comparison: i64) -> i64 {
    let code = match inline_value(comparison) {
        2 => 4,
        3 => 5,
        4 => 2,
        5 => 3,
        other => other,
    };
    crate::word::inline(code).unwrap_or(comparison)
}

/// Returns the operator of an ordering, as CPython names it in its errors.
pub(crate) fn symbol(comparison: i64) -> &'static str {
    match inline_value(comparison) {
        2 => "<",
        3 => "<=",
        4 => ">",
        _ => ">=",
    }
}

#[cfg(test)]
mod tests;
