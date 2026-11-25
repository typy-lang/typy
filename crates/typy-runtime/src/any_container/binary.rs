//! The operators of the built-in containers `Any` values hold, as CPython's containers define
//! them: `+` of two lists or two tuples, `*` of a list or a tuple and an `int`, `|`, `&`, `-`
//! and `^` of two sets, and `|` of two dicts. An augmented operator changes a list, a set or a
//! dict in place, as `+=` extends a list by any iterable (TYP-25).

use super::method::typy_rt_any_method;
use crate::Raising;
use crate::dict::DictObject;
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_INT_TYPE_ID, DICT_TYPE_ID, LIST_TYPE_ID,
    ObjectHeader, SET_TYPE_ID, TUPLE_TYPE_ID,
};
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::string::StrObject;
use crate::type_object::type_of;

/// Returns `left symbol right`, where `symbol` is a binary operator or an augmented one such
/// as `+=`, as an object with a reference of its own, or the `TypeError` CPython raises for
/// operands it does not take.
///
/// # Safety
///
/// `left` and `right` point to live objects, and `symbol` to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_binary(
    left: *mut ObjectHeader,
    right: *mut ObjectHeader,
    symbol: *const StrObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the type IDs say what the objects are.
    unsafe {
        let text = crate::string::ascii_bytes(symbol).unwrap_or_default();
        let (operator, in_place) = match text.strip_suffix(b"=") {
            Some(operator) => (operator, true),
            None => (text, false),
        };
        let (kinds, counted) = ((*left).type_id, is_count(right));
        match (operator, kinds, (*right).type_id) {
            (b"+", LIST_TYPE_ID, _) if in_place => in_place_call(left, "extend", right),
            (b"+", LIST_TYPE_ID, LIST_TYPE_ID) | (b"+", TUPLE_TYPE_ID, TUPLE_TYPE_ID) => {
                Raising::ok(joined(left.cast(), right.cast()).cast())
            }
            (b"*", LIST_TYPE_ID | TUPLE_TYPE_ID, _) if counted => {
                repeated(left.cast(), right, in_place && kinds == LIST_TYPE_ID)
            }
            (b"*", _, LIST_TYPE_ID | TUPLE_TYPE_ID) if is_count(left) => {
                repeated(right.cast(), left, false)
            }
            (b"|" | b"&" | b"-" | b"^", SET_TYPE_ID, SET_TYPE_ID) => {
                let name = set_method(operator, in_place);
                if in_place {
                    in_place_call(left, name, right)
                } else {
                    call(left, name, right)
                }
            }
            (b"|", DICT_TYPE_ID, _) if in_place => in_place_call(left, "update", right),
            (b"|", DICT_TYPE_ID, DICT_TYPE_ID) => merged(left.cast(), right),
            (b"**", _, _) if counted && is_count(left) => power(left, right),
            _ => Raising::error(
                core::ptr::null_mut(),
                crate::any_failure::typy_rt_any_operands_error(
                    symbol,
                    type_of(left),
                    type_of(right),
                ),
            ),
        }
    }
}

/// Returns true for an `int` or a `bool`, which repeats a sequence.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn is_count(object: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    let type_id = unsafe { (*object).type_id };
    matches!(
        type_id,
        BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID
    )
}

/// Returns `base ** exponent` of two `int`s as CPython computes it: an `int` for an exponent
/// that is not negative, and a `float` otherwise, which typed code reads only for a literal
/// exponent (EXP-04).
///
/// # Safety
///
/// Both point to live `int`s or `bool`s.
unsafe fn power(
    base: *mut ObjectHeader,
    exponent: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee; each word is its live object's.
    unsafe {
        let (base, exponent) = (
            crate::boxed::int_word(base).unwrap_or(0),
            crate::boxed::int_word(exponent).unwrap_or(0),
        );
        let negative = if crate::word::is_inline(exponent) {
            crate::word::inline_value(exponent) < 0
        } else {
            crate::int::is_negative(exponent)
        };
        if !negative {
            let raised = crate::int::typy_rt_int_power(base, exponent);
            if !raised.exception.is_null() {
                return Raising::error(failed, raised.exception);
            }
            let boxed = crate::boxed::typy_rt_box_int(raised.value);
            crate::refcount::typy_rt_int_decrement(raised.value);
            return Raising::ok(boxed);
        }
        let (base, exponent) = (
            crate::float::int_to_float(base),
            crate::float::int_to_float(exponent),
        );
        for raised in [&base, &exponent] {
            if !raised.exception.is_null() {
                return Raising::error(failed, raised.exception);
            }
        }
        let result = crate::float::float_power(base.value, exponent.value);
        if !result.exception.is_null() {
            return Raising::error(failed, result.exception);
        }
        Raising::ok(crate::boxed::typy_rt_box_float(result.value))
    }
}

/// Returns the method of a set that an operator of sets calls.
const fn set_method(operator: &[u8], in_place: bool) -> &'static str {
    match (operator, in_place) {
        (b"|", false) => "union",
        (b"|", true) => "update",
        (b"&", false) => "intersection",
        (b"&", true) => "intersection_update",
        (b"-", false) => "difference",
        (b"-", true) => "difference_update",
        (_, false) => "symmetric_difference",
        (_, true) => "symmetric_difference_update",
    }
}

/// Returns `left + right` of two lists or two tuples: of the items' own type when the two hold
/// one, and of open items otherwise.
///
/// # Safety
///
/// Both point to live lists, or to live tuples.
unsafe fn joined(left: *const ListObject, right: *const ListObject) -> *mut ListObject {
    // SAFETY: the caller's guarantee; every index stays below each length.
    unsafe {
        if (*left).item_type() == (*right).item_type() {
            return crate::list::typy_rt_list_concat(left, right);
        }
        let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
        let result = crate::list::new_list(open, (*left).length + (*right).length);
        for list in [left, right] {
            let item_type = (*list).item_type();
            for index in 0..(*list).length {
                let object = item_type.object((*list).item(index));
                crate::list::push_retained(result, object.expose_provenance() as u64);
                typy_rt_decrement(object);
            }
        }
        crate::list::same_type(result, left)
    }
}

/// Returns `sequence * count`, or with `in_place` repeats the list in place and returns it.
///
/// # Safety
///
/// `sequence` points to a live list or tuple, and `count` to a live `int` or `bool`.
unsafe fn repeated(
    sequence: *mut ListObject,
    count: *mut ObjectHeader,
    in_place: bool,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let word = crate::boxed::typy_rt_unbox_int(count);
        let made = crate::list::typy_rt_list_repeat(sequence, word);
        crate::refcount::typy_rt_int_decrement(word);
        if made.value.is_null() || !in_place {
            return Raising {
                value: made.value.cast(),
                exception: made.exception,
            };
        }
        crate::list::typy_rt_list_clear(sequence);
        crate::list::typy_rt_list_extend(sequence, made.value);
        typy_rt_decrement(made.value.cast());
        typy_rt_increment(sequence.cast());
        Raising::ok(sequence.cast())
    }
}

/// Returns `left.name(right)` through the methods of the collections `Any` values hold.
///
/// # Safety
///
/// Both point to live objects, and `left` has the method `name`.
pub(super) unsafe fn call(
    left: *mut ObjectHeader,
    name: &str,
    right: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let method = crate::string::from_str(name);
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let arguments = crate::list::new_list(open, 1);
    let keywords = crate::dict::typy_rt_dict_new(
        crate::word::small(crate::list::ItemKind::Object as usize),
        0,
        crate::word::small(usize::try_from(OPEN_ITEMS).unwrap_or(0)),
        0,
        crate::word::small(0),
    );
    // SAFETY: the caller's guarantee; each object made here is released.
    unsafe {
        crate::list::push_retained(arguments, right.expose_provenance() as u64);
        let result = typy_rt_any_method(method, left, arguments, keywords);
        for object in [
            method.cast(),
            arguments.cast(),
            keywords.cast::<ObjectHeader>(),
        ] {
            typy_rt_decrement(object);
        }
        result
    }
}

/// Calls `left.name(right)`, a method that changes `left`, and returns `left`, as an
/// augmented operator gives the container it changed.
///
/// # Safety
///
/// Both point to live objects, and `left` has the method `name`.
pub(super) unsafe fn in_place_call(
    left: *mut ObjectHeader,
    name: &str,
    right: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the method gives `None`, released here.
    unsafe {
        let result = call(left, name, right);
        if result.value.is_null() {
            return result;
        }
        typy_rt_decrement(result.value);
        typy_rt_increment(left);
        Raising::ok(left)
    }
}

/// Returns `left | right` of two dicts: a copy of `left` updated with `right`.
///
/// # Safety
///
/// `left` points to a live dict, and `right` to a live dict.
unsafe fn merged(left: *mut DictObject, right: *mut ObjectHeader) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the copy is released when the update fails.
    unsafe {
        let copy = crate::dict::typy_rt_dict_copy(left).cast::<ObjectHeader>();
        let updated = in_place_call(copy, "update", right);
        typy_rt_decrement(copy);
        updated
    }
}

#[cfg(test)]
mod tests;
