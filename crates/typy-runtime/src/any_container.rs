//! The built-in collections an `Any` value holds, read and written by the item kind each
//! records, with CPython's errors (TYP-25, ADR-0126). A write takes a value its item kind
//! holds; a collection of object items of one declared type takes none, since its declared
//! type is not known here.
#![allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]

use crate::dict::DictObject;
use crate::exception::ExceptionKind;
use crate::header::{
    BYTEARRAY_TYPE_ID, BYTES_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, LIST_TYPE_ID, ObjectHeader,
    RANGE_TYPE_ID, SET_TYPE_ID, STR_TYPE_ID, TUPLE_TYPE_ID,
};
use crate::list::{ItemType, ListObject, objects_equal};
use crate::message::MessageBuffer;
use crate::range::RangeObject;
use crate::refcount::typy_rt_decrement;
use crate::set::SetObject;
use crate::string::StrObject;
use crate::type_object::type_of;
use crate::{ExceptionObject, Raising};

/// Returns `container[key]` as an object with a reference of its own: an item of a list or a
/// tuple by its position, a value of a dict by its key, a character of a `str`, a byte of
/// `bytes` or a bytearray, or a number of a range, each boxed as its kind says.
///
/// # Safety
///
/// `container` and `key` point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_get_item(
    container: *mut ObjectHeader,
    key: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee; the type ID says how each object is laid out.
    unsafe {
        match (*container).type_id {
            LIST_TYPE_ID | TUPLE_TYPE_ID => {
                let list = container.cast::<ListObject>();
                let Some(index) = crate::boxed::int_word(key) else {
                    return Raising::error(failed, indices(container, key));
                };
                let item = crate::list::typy_rt_list_get(list, index);
                if !item.exception.is_null() {
                    return Raising::error(failed, item.exception);
                }
                Raising::ok((*list).item_type().object(item.value))
            }
            DICT_TYPE_ID => dict_value(container.cast::<DictObject>(), key),
            STR_TYPE_ID => {
                let Some(index) = crate::boxed::int_word(key) else {
                    return Raising::error(failed, string_indices(key));
                };
                let found = crate::string::typy_rt_str_index(container.cast::<StrObject>(), index);
                Raising {
                    value: found.value.cast(),
                    exception: found.exception,
                }
            }
            BYTES_TYPE_ID | BYTEARRAY_TYPE_ID | RANGE_TYPE_ID => {
                let Some(index) = crate::boxed::int_word(key) else {
                    return Raising::error(failed, indices(container, key));
                };
                let found = if (*container).type_id == RANGE_TYPE_ID {
                    crate::range::typy_rt_range_get(container.cast::<RangeObject>(), index)
                } else {
                    crate::bytes::typy_rt_bytes_get(container.cast::<StrObject>(), index)
                };
                if !found.exception.is_null() {
                    return Raising::error(failed, found.exception);
                }
                Raising::ok(crate::boxed::typy_rt_box_int(found.value))
            }
            _ => Raising::error(failed, refused(container, "' object is not subscriptable")),
        }
    }
}

/// Returns the value of `key` in a dict as an object with a reference of its own, or
/// CPython's `KeyError`: a key the dict's key kind cannot hold is in no entry.
///
/// # Safety
///
/// `dict` points to a live dict and `key` to a live object.
unsafe fn dict_value(dict: *mut DictObject, key: *mut ObjectHeader) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let refused = unhashable(key, "dict key");
        if !refused.is_null() {
            return Raising::error(core::ptr::null_mut(), refused);
        }
        let key_type = (*dict).key_type();
        if let Some(item) = key_type.sought(key) {
            let found = crate::dict::find(dict, item, key_type.hash(item));
            key_type.release_sought(item);
            if let Some(position) = found {
                return Raising::ok((*dict).value_type().object((*dict).value(position)));
            }
        }
        let open = ItemType::of(crate::list::OPEN_ITEMS, core::ptr::null());
        let error = crate::exception::key_error(open, key.expose_provenance() as u64);
        Raising::error(core::ptr::null_mut(), crate::slot::or_pending(error))
    }
}

/// Sets `container[key] = value`: an item of a list by its position, or an entry of a dict,
/// when the item kind takes the value, raising `TypeError` otherwise; returns true.
///
/// # Safety
///
/// `container`, `key` and `value` point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_set_item(
    container: *mut ObjectHeader,
    key: *mut ObjectHeader,
    value: *mut ObjectHeader,
) -> Raising<bool> {
    // SAFETY: the caller's guarantee; the type ID says how each object is laid out.
    unsafe {
        match (*container).type_id {
            // A slice takes the items of any iterable (DAT-13).
            LIST_TYPE_ID if (*key).type_id == crate::header::SLICE_TYPE_ID => {
                let raised = delete::assign_slice(container.cast(), key, value);
                if raised.is_null() {
                    Raising::ok(true)
                } else {
                    Raising::error(false, raised)
                }
            }
            LIST_TYPE_ID => {
                let list = container.cast::<ListObject>();
                let Some(index) = crate::boxed::int_word(key) else {
                    return Raising::error(false, indices(container, key));
                };
                let item_type = (*list).item_type();
                let Some(item) = item_type.taken(value) else {
                    return Raising::error(false, untaken("list", value));
                };
                let raised = crate::list::typy_rt_list_set(list, index, item);
                item_type.release(item);
                if raised.is_null() {
                    Raising::ok(true)
                } else {
                    Raising::error(false, raised)
                }
            }
            DICT_TYPE_ID => {
                let refused = unhashable(key, "dict key");
                if !refused.is_null() {
                    return Raising::error(false, refused);
                }
                let dict = container.cast::<DictObject>();
                let (key_type, value_type) = ((*dict).key_type(), (*dict).value_type());
                let Some(entry_key) = key_type.taken(key) else {
                    return Raising::error(false, untaken("dict", key));
                };
                let Some(entry_value) = value_type.taken(value) else {
                    key_type.release(entry_key);
                    return Raising::error(false, untaken("dict", value));
                };
                crate::dict::typy_rt_dict_set(dict, entry_key, entry_value);
                key_type.release(entry_key);
                value_type.release(entry_value);
                Raising::ok(true)
            }
            _ => Raising::error(
                false,
                refused(container, "' object does not support item assignment"),
            ),
        }
    }
}

/// Returns `len(object)` as an `int` word: the number of items of a built-in collection, or
/// CPython's `TypeError` for an object without one.
///
/// # Safety
///
/// `object` points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_length(object: *mut ObjectHeader) -> Raising<i64> {
    // SAFETY: the caller's guarantee; the type ID says how the object is laid out.
    let length = unsafe {
        match (*object).type_id {
            LIST_TYPE_ID | TUPLE_TYPE_ID => (*object.cast::<ListObject>()).length,
            DICT_TYPE_ID => (*object.cast::<DictObject>()).used,
            DICT_VIEW_TYPE_ID => (*(*object.cast::<crate::dict::view::ViewObject>()).dict).used,
            SET_TYPE_ID => (*object.cast::<SetObject>()).used,
            STR_TYPE_ID | BYTES_TYPE_ID | BYTEARRAY_TYPE_ID => {
                crate::string::length(object.cast::<StrObject>())
            }
            RANGE_TYPE_ID => {
                return crate::range::typy_rt_range_length(object.cast::<RangeObject>());
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str("object of type '");
                message.push_str(type_of(object).name());
                message.push_str("' has no len()");
                return Raising::error(0, message.raise(ExceptionKind::TypeError));
            }
        }
    };
    Raising::ok(crate::word::inline(i64::try_from(length).unwrap_or(i64::MAX)).unwrap_or(1))
}

/// Returns `value in container`: an item, a key or a member equal to the value, a substring
/// of a `str`, or CPython's `TypeError` for an object that is no container.
///
/// # Safety
///
/// `container` and `value` point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_contains(
    container: *mut ObjectHeader,
    value: *mut ObjectHeader,
) -> Raising<bool> {
    // SAFETY: the caller's guarantee; the type ID says how each object is laid out.
    unsafe {
        match (*container).type_id {
            LIST_TYPE_ID | TUPLE_TYPE_ID => {
                let list = &*container.cast::<ListObject>();
                let item_type = list.item_type();
                let found = (0..list.length).any(|index| {
                    let object = item_type.object(list.item(index));
                    let equal = objects_equal(value, object);
                    typy_rt_decrement(object);
                    equal
                });
                Raising::ok(found)
            }
            DICT_TYPE_ID => {
                let refused = unhashable(value, "dict key");
                if !refused.is_null() {
                    return Raising::error(false, refused);
                }
                let dict = container.cast::<DictObject>();
                let key_type = (*dict).key_type();
                let Some(item) = key_type.sought(value) else {
                    return Raising::ok(false);
                };
                let held = crate::dict::typy_rt_dict_contains(dict, item);
                key_type.release_sought(item);
                Raising::ok(held)
            }
            // CPython looks for a set in a set as a `frozenset`, which no set holds in TyPy.
            SET_TYPE_ID if (*value).type_id == SET_TYPE_ID => Raising::ok(false),
            SET_TYPE_ID => {
                let refused = unhashable(value, "set element");
                if !refused.is_null() {
                    return Raising::error(false, refused);
                }
                let set = container.cast::<SetObject>();
                let item_type = (*set).item_type();
                let Some(item) = item_type.sought(value) else {
                    return Raising::ok(false);
                };
                let held = crate::set::typy_rt_set_contains(set, item);
                item_type.release_sought(item);
                Raising::ok(held)
            }
            RANGE_TYPE_ID => Raising::ok(range_contains(container.cast::<RangeObject>(), value)),
            BYTES_TYPE_ID | BYTEARRAY_TYPE_ID => bytes_contains(container, value),
            DICT_VIEW_TYPE_ID => {
                let view = container.cast::<crate::dict::view::ViewObject>();
                let refused = view_key_unhashable(view, value);
                if !refused.is_null() {
                    return Raising::error(false, refused);
                }
                Raising::ok(view_contains(view, value))
            }
            STR_TYPE_ID => {
                if (*value).type_id != STR_TYPE_ID {
                    let mut message = MessageBuffer::new();
                    message.push_str("'in <string>' requires string as left operand, not ");
                    message.push_str(type_of(value).name());
                    return Raising::error(false, message.raise(ExceptionKind::TypeError));
                }
                Raising::ok(crate::string::typy_rt_str_contains(
                    container.cast::<StrObject>(),
                    value.cast::<StrObject>(),
                ))
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str("argument of type '");
                message.push_str(type_of(container).name());
                message.push_str("' is not a container or iterable");
                Raising::error(false, message.raise(ExceptionKind::TypeError))
            }
        }
    }
}

/// Returns a bound of a slice an `Any` value holds as an `int | None` word, 0 for `None`: an
/// `int` or a `bool` as its `int` word, with a reference of its own, or CPython's `TypeError`
/// for any other object.
///
/// # Safety
///
/// `bound` points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_slice_bound(bound: *mut ObjectHeader) -> Raising<i64> {
    use crate::header::{BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_INT_TYPE_ID};
    // SAFETY: the caller's guarantee; the type ID says what the object is.
    unsafe {
        match (*bound).type_id {
            crate::header::NONE_OBJECT_TYPE_ID => Raising::ok(0),
            BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID => {
                Raising::ok(crate::boxed::typy_rt_unbox_int(bound))
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str("slice indices must be integers or have an __index__ method");
                Raising::error(0, message.raise(ExceptionKind::TypeError))
            }
        }
    }
}

/// Returns whether `left` and `right`, objects `Any` values hold, stand in the comparison
/// whose code is the `int` word `comparison`, as CPython orders them, or CPython's
/// `TypeError` for objects whose types do not order.
///
/// # Safety
///
/// Both point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_order(
    left: *mut ObjectHeader,
    right: *mut ObjectHeader,
    comparison: i64,
) -> Raising<bool> {
    let open = ItemType::of(crate::list::OPEN_ITEMS, core::ptr::null());
    // SAFETY: the caller's guarantee; open items are objects.
    let ordered = unsafe {
        open.order(
            left.expose_provenance() as u64,
            right.expose_provenance() as u64,
            comparison,
        )
    };
    let raised = crate::slot::or_pending(core::ptr::null_mut());
    if raised.is_null() {
        Raising::ok(ordered)
    } else {
        Raising::error(false, raised)
    }
}

/// Returns whether a range holds `value`: an `int` by its arithmetic, and any other object
/// when one of the range's numbers equals it, as CPython compares them.
///
/// # Safety
///
/// `range` points to a live range and `value` to a live object.
unsafe fn range_contains(range: *const RangeObject, value: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe {
        if let Some(word) = crate::boxed::int_word(value) {
            return crate::range::typy_rt_range_contains(range, word);
        }
        if !crate::boxed::holds_number(value) {
            return false;
        }
        let length = crate::range::typy_rt_range_length(range);
        if !length.exception.is_null() {
            typy_rt_decrement(length.exception.cast());
            return false;
        }
        let count = crate::word::inline_value(length.value);
        (0..count).any(|index| {
            let Some(word) = crate::word::inline(index) else {
                return false;
            };
            let number = crate::range::typy_rt_range_get(range, word);
            let object = crate::boxed::typy_rt_box_int(number.value);
            crate::refcount::typy_rt_int_decrement(number.value);
            let equal = objects_equal(value, object);
            typy_rt_decrement(object);
            equal
        })
    }
}

/// Returns whether `bytes` or a bytearray holds `value`: a byte of an `int`, which raises
/// `ValueError` outside 0 to 255, or the bytes of a bytes-like value; any other value raises
/// CPython's `TypeError`.
///
/// # Safety
///
/// `container` and `value` point to live objects.
unsafe fn bytes_contains(container: *mut ObjectHeader, value: *mut ObjectHeader) -> Raising<bool> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let data = container.cast::<StrObject>();
        if let Some(word) = crate::boxed::int_word(value) {
            return crate::bytes::typy_rt_bytes_contains_byte(data, word);
        }
        if matches!((*value).type_id, BYTES_TYPE_ID | BYTEARRAY_TYPE_ID) {
            return Raising::ok(crate::bytes::typy_rt_bytes_contains(
                data,
                value.cast::<StrObject>(),
            ));
        }
        let mut message = MessageBuffer::new();
        message.push_str("a bytes-like object is required, not '");
        message.push_str(type_of(value).name());
        message.push_str("'");
        Raising::error(false, message.raise(ExceptionKind::TypeError))
    }
}

/// Returns whether a dict's view holds `value`: a key, a value equal to it, or for the items
/// a pair whose key maps to an equal value.
///
/// # Safety
///
/// `view` points to a live view and `value` to a live object.
unsafe fn view_contains(
    view: *mut crate::dict::view::ViewObject,
    value: *mut ObjectHeader,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe {
        let dict = (*view).dict;
        let (key_type, value_type) = ((*dict).key_type(), (*dict).value_type());
        match (*view).kind {
            0 => {
                let Some(key) = key_type.sought(value) else {
                    return false;
                };
                let found = crate::dict::typy_rt_dict_contains(dict, key);
                key_type.release_sought(key);
                found
            }
            1 => (0..(*dict).filled).any(|position| {
                if !(*dict).is_live(position) {
                    return false;
                }
                let object = value_type.object((*dict).value(position));
                let equal = objects_equal(value, object);
                typy_rt_decrement(object);
                equal
            }),
            _ => {
                if (*value).type_id != TUPLE_TYPE_ID {
                    return false;
                }
                let pair = &*value.cast::<ListObject>();
                if pair.length != 2 {
                    return false;
                }
                let item_type = pair.item_type();
                let (key, held) = (
                    item_type.object(pair.item(0)),
                    item_type.object(pair.item(1)),
                );
                let found = match (key_type.sought(key), value_type.sought(held)) {
                    (Some(entry_key), Some(entry_value)) => {
                        let found =
                            crate::dict::typy_rt_dict_has_item(dict, entry_key, entry_value);
                        key_type.release_sought(entry_key);
                        value_type.release_sought(entry_value);
                        found
                    }
                    (entry_key, entry_value) => {
                        if let Some(entry_key) = entry_key {
                            key_type.release_sought(entry_key);
                        }
                        if let Some(entry_value) = entry_value {
                            value_type.release_sought(entry_value);
                        }
                        false
                    }
                };
                typy_rt_decrement(key);
                typy_rt_decrement(held);
                found
            }
        }
    }
}

/// Returns CPython's `TypeError` for a value looked for in a view of a dict's keys, or for
/// the key of a pair looked for in a view of its items, that cannot be hashed; null otherwise.
///
/// # Safety
///
/// `view` points to a live view and `value` to a live object.
unsafe fn view_key_unhashable(
    view: *const crate::dict::view::ViewObject,
    value: *mut ObjectHeader,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee; a tuple object is laid out as a list.
    unsafe {
        match (*view).kind {
            0 => unhashable(value, "dict key"),
            2 if (*value).type_id == TUPLE_TYPE_ID && (*value.cast::<ListObject>()).length == 2 => {
                let pair = &*value.cast::<ListObject>();
                let key = pair.item_type().object(pair.item(0));
                let refused = unhashable(key, "dict key");
                typy_rt_decrement(key);
                refused
            }
            _ => core::ptr::null_mut(),
        }
    }
}

/// Returns CPython 3.15's `TypeError` for `object` used as a `place`, a dict key or a set
/// element, when it cannot be hashed: `cannot use 'list' as a dict key (unhashable type:
/// 'list')`, naming a tuple and the item in it that has no hash; null for an object that can.
///
/// # Safety
///
/// `object` points to a live object.
pub(crate) unsafe fn unhashable(object: *mut ObjectHeader, place: &str) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let Some(part) = (unsafe { unhashable_part(object) }) else {
        return core::ptr::null_mut();
    };
    let mut message = MessageBuffer::new();
    message.push_str("cannot use '");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { type_of(object) }.name());
    message.push_str("' as a ");
    message.push_str(place);
    message.push_str(" (unhashable type: '");
    message.push_str(part.name());
    message.push_str("')");
    message.raise(ExceptionKind::TypeError)
}

/// Returns the type of the first part of `object` that has no hash: the object itself, or an
/// item of a tuple, looked for item by item; `None` when every part has one.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn unhashable_part(
    object: *mut ObjectHeader,
) -> Option<&'static crate::type_object::TypeObject> {
    // SAFETY: the caller's guarantee; a tuple object is laid out as a list of live items.
    unsafe {
        if (*object).type_id == TUPLE_TYPE_ID {
            let tuple = &*object.cast::<ListObject>();
            let item_type = tuple.item_type();
            return (0..tuple.length).find_map(|index| {
                let item = item_type.object(tuple.item(index));
                let part = unhashable_part(item);
                typy_rt_decrement(item);
                part
            });
        }
        let found = type_of(object);
        found.hash.is_none().then_some(found)
    }
}

/// Returns CPython's `TypeError` for an index of a list, a tuple, bytes or a range that is
/// no `int`: `list indices must be integers or slices, not str`.
///
/// # Safety
///
/// Both point to live objects.
pub(super) unsafe fn indices(
    container: *mut ObjectHeader,
    key: *mut ObjectHeader,
) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    // SAFETY: the caller's guarantee.
    unsafe {
        message.push_str(type_of(container).name());
        message.push_str(" indices must be integers or slices, not ");
        message.push_str(type_of(key).name());
    }
    message.raise(ExceptionKind::TypeError)
}

/// Returns CPython's `TypeError` for an index of a `str` that is no `int`.
///
/// # Safety
///
/// `key` points to a live object.
unsafe fn string_indices(key: *mut ObjectHeader) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("string indices must be integers, not '");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { type_of(key) }.name());
    message.push_str("'");
    message.raise(ExceptionKind::TypeError)
}

/// Returns CPython's `TypeError` for an operation the object's type does not support, written
/// as the type's name followed by `rest`.
///
/// # Safety
///
/// `object` points to a live object.
pub(super) unsafe fn refused(object: *mut ObjectHeader, rest: &str) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("'");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { type_of(object) }.name());
    message.push_str(rest);
    message.raise(ExceptionKind::TypeError)
}

/// Returns the `TypeError` of a write through `Any` that the collection's item kind does not
/// take: a value of another type than the one held by value, or any value where the items are
/// objects of one declared type (ADR-0126).
///
/// # Safety
///
/// `value` points to a live object.
unsafe fn untaken(collection: &str, value: *mut ObjectHeader) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("this ");
    message.push_str(collection);
    message.push_str(" holds items of one declared type, which takes no ");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { type_of(value) }.name());
    message.push_str(" through Any");
    message.raise(ExceptionKind::TypeError)
}

mod binary;
mod class_test;
mod convert;
mod delete;
mod iterable;
mod method;
mod slice;
#[cfg(test)]
mod tests;
