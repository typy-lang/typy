//! Lists as values: `+`, `*` and the comparisons, as CPython's `list_concat`, `list_repeat`
//! and `list_richcompare` give them.

use super::{ListObject, new_list, push_retained};
use crate::Raising;
use crate::exception::{ExceptionKind, raise};
use crate::word::inline_value;

/// Returns `left + right`, a new list of the items of both.
///
/// # Safety
///
/// Both point to live lists of one item kind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_list_concat(
    left: *const ListObject,
    right: *const ListObject,
) -> *mut ListObject {
    // SAFETY: the caller passes live lists; every index stays below each length.
    unsafe {
        let result = super::same_type(
            new_list((*left).item_type(), (*left).length + (*right).length),
            left,
        );
        for list in [left, right] {
            for index in 0..(*list).length {
                push_retained(result, (*list).item(index));
            }
        }
        result
    }
}

/// Returns `list * count`, the items repeated `count` times; an empty list for a count below one.
///
/// # Safety
///
/// `list` points to a live list, and `count` is an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_list_repeat(
    list: *const ListObject,
    count: i64,
) -> Raising<*mut ListObject> {
    // SAFETY: the caller passes a live list and an `int` word; every index stays below its
    // length.
    unsafe {
        let Some(times) = crate::int::repeat_count(count) else {
            let error = raise(
                ExceptionKind::OverflowError,
                "cannot fit 'int' into an index-sized integer",
            );
            return Raising::error(core::ptr::null_mut(), error);
        };
        // Nothing repeated stays empty, however many times.
        let times = if (*list).length == 0 { 0 } else { times };
        // A length past the address space runs out of memory when it is allocated.
        let total = (*list).length.saturating_mul(times);
        let result = super::same_type(new_list((*list).item_type(), total), list);
        for _ in 0..times {
            for index in 0..(*list).length {
                push_retained(result, (*list).item(index));
            }
        }
        Raising::ok(result)
    }
}

/// Returns whether two lists stand in the comparison whose code is the `int` word `comparison`.
/// The first pair of items that are not equal decides it; when one list runs out first, the
/// lengths do. Lists of two item types, as an `object` or an `Any` value orders them, compare
/// item by item as each holds its items (TYP-25).
///
/// # Safety
///
/// Both point to live lists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_list_compare(
    left: *const ListObject,
    right: *const ListObject,
    comparison: i64,
) -> bool {
    // SAFETY: the caller passes live lists; every index stays below both lengths.
    unsafe {
        let (item_type, other) = ((*left).item_type(), (*right).item_type());
        let shared = (*left).length.min((*right).length);
        for index in 0..shared {
            let (a, b) = ((*left).item(index), (*right).item(index));
            if !super::values_equal(item_type, a, other, b) {
                return match inline_value(comparison) {
                    0 => false,
                    1 => true,
                    _ if item_type == other => item_type.order(a, b, comparison),
                    _ => super::values_order(item_type, a, other, b, comparison),
                };
            }
        }
        crate::compare::holds((*left).length.cmp(&(*right).length), comparison)
    }
}
