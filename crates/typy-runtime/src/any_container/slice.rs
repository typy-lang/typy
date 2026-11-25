//! A slice of a built-in sequence an `Any` value holds, as its type slices it, with bounds
//! that are objects: `None` for a missing one, an `int` or a `bool` for one that is given
//! (TYP-25).

use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_INT_TYPE_ID, BYTEARRAY_TYPE_ID, BYTES_TYPE_ID,
    LIST_TYPE_ID, NONE_OBJECT_TYPE_ID, ObjectHeader, RANGE_TYPE_ID, STR_TYPE_ID, TUPLE_TYPE_ID,
};
use crate::message::MessageBuffer;

/// Returns `container[lower:upper:step]` as an object with a reference of its own: a list, a
/// tuple, a `str`, `bytes`, a bytearray or a range of the items the bounds select, or the
/// `TypeError` CPython raises for a bound that is no integer or a container it does not
/// slice.
///
/// # Safety
///
/// Each points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_slice(
    container: *mut ObjectHeader,
    lower: *mut ObjectHeader,
    upper: *mut ObjectHeader,
    step: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee; the type ID says how each object is laid out.
    unsafe {
        let mut words = [crate::word::small(0); 3];
        let mut present = 0;
        for (index, (bound, flag)) in [
            (lower, crate::slice::START),
            (upper, crate::slice::STOP),
            (step, crate::slice::STEP),
        ]
        .into_iter()
        .enumerate()
        {
            match (*bound).type_id {
                NONE_OBJECT_TYPE_ID => {}
                BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID => {
                    words[index] = crate::boxed::typy_rt_unbox_int(bound);
                    present |= flag;
                }
                _ => {
                    release(&words);
                    return Raising::error(failed, refused_bound());
                }
            }
        }
        let [first, last, stride] = words;
        let present = crate::word::inline(present).unwrap_or(0);
        let sliced: Raising<*mut ObjectHeader> = match (*container).type_id {
            LIST_TYPE_ID | TUPLE_TYPE_ID => cast(crate::list::typy_rt_list_slice(
                container.cast(),
                first,
                last,
                stride,
                present,
            )),
            STR_TYPE_ID => cast(crate::string::typy_rt_str_slice(
                container.cast(),
                first,
                last,
                stride,
                present,
            )),
            BYTES_TYPE_ID => cast(crate::bytes::typy_rt_bytes_slice(
                container.cast(),
                first,
                last,
                stride,
                present,
            )),
            BYTEARRAY_TYPE_ID => cast(crate::bytearray::typy_rt_bytearray_slice(
                container.cast(),
                first,
                last,
                stride,
                present,
            )),
            RANGE_TYPE_ID => cast(crate::range::object::typy_rt_range_slice(
                container.cast(),
                first,
                last,
                stride,
                present,
            )),
            // A slice is hashable since Python 3.12, so a dict looks it up as a key.
            crate::header::DICT_TYPE_ID => {
                let given = |index: usize, flag: i64| {
                    if inline_flags(present) & flag == 0 {
                        0
                    } else {
                        words[index]
                    }
                };
                let key = crate::slice::object::typy_rt_slice_new(
                    given(0, crate::slice::START),
                    given(1, crate::slice::STOP),
                    given(2, crate::slice::STEP),
                );
                let open = crate::list::ItemType::of(crate::list::OPEN_ITEMS, core::ptr::null());
                let error = crate::exception::key_error(open, key.expose_provenance() as u64);
                crate::refcount::typy_rt_decrement(key.cast());
                Raising::error(failed, error)
            }
            _ => Raising::error(failed, unsubscriptable(container)),
        };
        release(&words);
        sliced
    }
}

/// Returns a result of a pointer to a particular object as one to an object.
fn cast<T>(result: Raising<*mut T>) -> Raising<*mut ObjectHeader> {
    Raising {
        value: result.value.cast(),
        exception: result.exception,
    }
}

/// Releases the `int` words of the bounds, each a large integer's or an inline one.
///
/// # Safety
///
/// Each word is an `int` word with a reference of its own to a large integer.
unsafe fn release(words: &[i64]) {
    for word in words {
        // SAFETY: the caller's guarantee.
        unsafe { crate::refcount::typy_rt_int_decrement(*word) };
    }
}

/// Returns CPython 3.15's `TypeError` for a slice bound that is no integer.
fn refused_bound() -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("slice indices must be integers or have an __index__ method");
    message.raise(ExceptionKind::TypeError)
}

/// Returns the bits of the given bounds that the `int` word `present` holds.
const fn inline_flags(present: i64) -> i64 {
    crate::word::inline_value(present)
}

/// Returns CPython's `TypeError` for a slice of an object its type does not slice:
/// `'int' object is not subscriptable`.
///
/// # Safety
///
/// `container` points to a live object.
unsafe fn unsubscriptable(container: *mut ObjectHeader) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("'");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { crate::type_object::type_of(container) }.name());
    message.push_str("' object is not subscriptable");
    message.raise(ExceptionKind::TypeError)
}

#[cfg(test)]
mod tests;
