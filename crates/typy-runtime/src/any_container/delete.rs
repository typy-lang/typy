//! `del container[key]`, `container[lower:upper:step] = values` and `{**mapping}` of values
//! held as `Any`, done as the type of the value does them (TYP-25).

use super::binary::{call, in_place_call};
use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{DICT_TYPE_ID, LIST_TYPE_ID, ObjectHeader, SLICE_TYPE_ID};
use crate::list::ListObject;
use crate::message::MessageBuffer;
use crate::refcount::typy_rt_decrement;

/// Removes `container[key]`: the item of a list at an index or the items of a slice, or the
/// entry of a dict, which raises `KeyError` for a missing key; CPython's `TypeError` for any
/// other container.
///
/// # Safety
///
/// Both point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_delete_item(
    container: *mut ObjectHeader,
    key: *mut ObjectHeader,
) -> Raising<bool> {
    // SAFETY: the caller's guarantee; the type ID says how each object is laid out.
    unsafe {
        let raised = match ((*container).type_id, (*key).type_id) {
            (LIST_TYPE_ID, SLICE_TYPE_ID) => {
                let ([first, last, stride], present) = crate::slice::object::parts(key.cast());
                crate::list::typy_rt_list_delete_slice(
                    container.cast(),
                    first,
                    last,
                    stride,
                    present,
                )
            }
            (LIST_TYPE_ID, _) => match crate::boxed::int_word(key) {
                Some(index) => crate::list::typy_rt_list_delete(container.cast(), index),
                None => super::indices(container, key),
            },
            (DICT_TYPE_ID, _) => {
                let removed = call(container, "pop", key);
                if !removed.value.is_null() {
                    typy_rt_decrement(removed.value);
                }
                removed.exception
            }
            _ => super::refused(container, "' object doesn't support item deletion"),
        };
        if raised.is_null() {
            Raising::ok(true)
        } else {
            Raising::error(false, raised)
        }
    }
}

/// Replaces the items `slice` selects of `list` with the items of `values`, any iterable,
/// each converted to the list's item type as `list.extend` converts it.
///
/// # Safety
///
/// `list` points to a live list, `slice` to a live slice, and `values` to a live object.
pub(super) unsafe fn assign_slice(
    list: *mut ListObject,
    slice: *mut ObjectHeader,
    values: *mut ObjectHeader,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee; the list of the values is released here.
    unsafe {
        let source = crate::list::new_list((*list).item_type(), 0);
        let taken = in_place_call(source.cast(), "extend", values);
        if !taken.exception.is_null() {
            typy_rt_decrement(source.cast());
            return taken.exception;
        }
        typy_rt_decrement(taken.value);
        let ([lower, upper, step], present) = crate::slice::object::parts(slice.cast());
        let raised =
            crate::list::typy_rt_list_assign_slice(list, lower, upper, step, present, source);
        typy_rt_decrement(source.cast());
        raised
    }
}

/// Returns `target` with the entries of `mapping` added, as `{**mapping}` in a dict display
/// adds them, or CPython's `TypeError` for an object that is not a mapping.
///
/// # Safety
///
/// `target` points to a live dict of open keys and values, and `mapping` to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_merge(
    target: *mut ObjectHeader,
    mapping: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the type ID says what the object is.
    unsafe {
        if (*mapping).type_id != DICT_TYPE_ID {
            let mut message = MessageBuffer::new();
            message.push_str("'");
            message.push_str(crate::type_object::type_of(mapping).name());
            message.push_str("' object is not a mapping");
            return Raising::error(
                core::ptr::null_mut(),
                message.raise(ExceptionKind::TypeError),
            );
        }
        in_place_call(target, "update", mapping)
    }
}

#[cfg(test)]
mod tests;
