//! The methods of a dict an `Any` value holds: a key is looked for as the dict's key kind
//! holds keys, and an entry is written as its kinds take the key and the value (TYP-25,
//! ADR-0126).

use super::table::Method;
use super::{Call, done, failed};
use crate::Raising;
use crate::any_container::{unhashable, untaken};
use crate::dict::DictObject;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{DICT_TYPE_ID, ObjectHeader};
use crate::list::{ItemType, OPEN_ITEMS};
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};

/// Returns the result of `method` of `dict`, called with `call`.
///
/// # Safety
///
/// `dict` points to a live dict, and `call` holds live objects.
pub(super) unsafe fn call(
    method: Method,
    dict: *mut DictObject,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        match method {
            Method::Keys => view(dict, 0),
            Method::Values => view(dict, 1),
            Method::Items => view(dict, 2),
            Method::Get => {
                let key = call.given(0);
                match found(dict, key) {
                    Err(error) => failed(error),
                    Ok(Some((position, item))) => {
                        (*dict).key_type().release(item);
                        Raising::ok((*dict).value_type().object((*dict).value(position)))
                    }
                    Ok(None) => Raising::ok(or_none(call.argument(1))),
                }
            }
            Method::Pop => pop(dict, call.given(0), call.argument(1)),
            Method::PopItem => pop_item(dict),
            Method::SetDefault => set_default(dict, call.given(0), call.argument(1)),
            Method::Update => update(dict, call),
            Method::Clear => {
                crate::dict::typy_rt_dict_clear(dict);
                done()
            }
            _ => Raising::ok(crate::dict::typy_rt_dict_copy(dict).cast()),
        }
    }
}

/// Returns a new view of the dict's keys, values or items, by the kind's code.
///
/// # Safety
///
/// `dict` points to a live dict.
unsafe fn view(dict: *mut DictObject, kind: usize) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    Raising::ok(unsafe { crate::dict::typy_rt_dict_view(dict, crate::word::small(kind)) }.cast())
}

/// Returns the position of the entry whose key equals `key` and the key as the dict's key
/// kind holds it, with a reference of its own; `None` when there is no such entry; or
/// CPython's `TypeError` for a key that cannot be hashed.
///
/// # Safety
///
/// `dict` points to a live dict, and `key` to a live object.
unsafe fn found(
    dict: *mut DictObject,
    key: *mut ObjectHeader,
) -> Result<Option<(usize, u64)>, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let refused = unhashable(key, "dict key");
        if !refused.is_null() {
            return Err(refused);
        }
        let key_type = (*dict).key_type();
        let Some(item) = key_type.sought(key) else {
            return Ok(None);
        };
        let Some(position) = crate::dict::find(dict, item, key_type.hash(item)) else {
            key_type.release(item);
            return Ok(None);
        };
        Ok(Some((position, item)))
    }
}

/// Returns `default` with a reference of its own, or `None` when it is not given.
///
/// # Safety
///
/// `default` points to a live object when given.
unsafe fn or_none(default: Option<*mut ObjectHeader>) -> *mut ObjectHeader {
    match default {
        Some(object) => {
            // SAFETY: the caller's guarantee.
            unsafe { typy_rt_increment(object) };
            object
        }
        None => crate::boxed::typy_rt_box_none(),
    }
}

/// Removes the entry of `key` and returns its value, or `default`, or CPython's `KeyError`.
/// An empty dict gives `default` without hashing the key, as CPython does.
///
/// # Safety
///
/// `dict` points to a live dict, and the objects are live.
unsafe fn pop(
    dict: *mut DictObject,
    key: *mut ObjectHeader,
    default: Option<*mut ObjectHeader>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        if (*dict).used == 0
            && let Some(object) = default
        {
            typy_rt_increment(object);
            return Raising::ok(object);
        }
        match found(dict, key) {
            Err(error) => failed(error),
            Ok(Some((_, item))) => {
                let removed = crate::dict::typy_rt_dict_pop(dict, item);
                (*dict).key_type().release(item);
                let value_type = (*dict).value_type();
                let object = value_type.object(removed.value);
                value_type.release(removed.value);
                Raising::ok(object)
            }
            Ok(None) if default.is_some() => Raising::ok(or_none(default)),
            Ok(None) => {
                let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
                failed(crate::exception::key_error(
                    open,
                    key.expose_provenance() as u64,
                ))
            }
        }
    }
}

/// Removes the last entry and returns it as a tuple of its key and value, or CPython's
/// `KeyError` for an empty dict.
///
/// # Safety
///
/// `dict` points to a live dict.
unsafe fn pop_item(dict: *mut DictObject) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the removed entry's references pass here.
    unsafe {
        let removed = crate::dict::typy_rt_dict_popitem(dict);
        if !removed.exception.is_null() {
            return failed(removed.exception);
        }
        let position = usize::try_from(crate::word::inline_value(removed.value)).unwrap_or(0);
        let (key_type, value_type) = ((*dict).key_type(), (*dict).value_type());
        let (key, value) = ((*dict).key(position), (*dict).value(position));
        let pair = super::items::pair(key_type.object(key), value_type.object(value));
        key_type.release(key);
        value_type.release(value);
        Raising::ok(pair)
    }
}

/// Returns the value of `key`, after adding it with `default`, or `None`, when it is missing.
///
/// # Safety
///
/// `dict` points to a live dict, and the objects are live.
unsafe fn set_default(
    dict: *mut DictObject,
    key: *mut ObjectHeader,
    default: Option<*mut ObjectHeader>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let value_type = (*dict).value_type();
        match found(dict, key) {
            Err(error) => failed(error),
            Ok(Some((position, item))) => {
                (*dict).key_type().release(item);
                Raising::ok(value_type.object((*dict).value(position)))
            }
            Ok(None) => {
                let value = or_none(default);
                let stored = store(dict, key, value);
                if stored.is_null() {
                    return Raising::ok(value);
                }
                typy_rt_decrement(value);
                failed(stored)
            }
        }
    }
}

/// Sets `dict[key] = value` when the dict's kinds take both, or returns CPython's `TypeError`
/// for a key that cannot be hashed, or the `TypeError` of a write the kinds do not take.
///
/// # Safety
///
/// `dict` points to a live dict, and both objects are live.
unsafe fn store(
    dict: *mut DictObject,
    key: *mut ObjectHeader,
    value: *mut ObjectHeader,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee; the dict takes references of its own.
    unsafe {
        let refused = unhashable(key, "dict key");
        if !refused.is_null() {
            return refused;
        }
        let (key_type, value_type) = ((*dict).key_type(), (*dict).value_type());
        let Some(entry_key) = key_type.taken(key) else {
            return untaken("dict", key);
        };
        let Some(entry_value) = value_type.taken(value) else {
            key_type.release(entry_key);
            return untaken("dict", value);
        };
        crate::dict::typy_rt_dict_set(dict, entry_key, entry_value);
        key_type.release(entry_key);
        value_type.release(entry_value);
        core::ptr::null_mut()
    }
}

/// Adds the entries of the positional argument, a dict or an iterable of pairs, then the
/// keywords, as `dict.update` does.
///
/// # Safety
///
/// `dict` points to a live dict, and `call` holds live objects.
unsafe fn update(dict: *mut DictObject, call: &Call<'_>) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        if let Some(other) = call.argument(0) {
            let raised = if (*other).type_id == DICT_TYPE_ID {
                store_all(dict, other.cast())
            } else {
                store_pairs(dict, other)
            };
            if !raised.is_null() {
                return failed(raised);
            }
        }
        let raised = store_all(dict, call.keywords.cast_mut());
        if raised.is_null() {
            done()
        } else {
            failed(raised)
        }
    }
}

/// Stores each entry of `other`, a dict, into `dict`.
///
/// # Safety
///
/// Both point to live dicts.
unsafe fn store_all(dict: *mut DictObject, other: *mut DictObject) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee; each entry read is live.
    unsafe {
        let (key_type, value_type) = ((*other).key_type(), (*other).value_type());
        for position in (*other).live_entries() {
            let key = key_type.object((*other).key(position));
            let value = value_type.object((*other).value(position));
            let raised = store(dict, key, value);
            typy_rt_decrement(key);
            typy_rt_decrement(value);
            if !raised.is_null() {
                return raised;
            }
        }
        core::ptr::null_mut()
    }
}

/// Stores each pair `iterable` gives into `dict`, with CPython's errors for an element that
/// is not a pair.
///
/// # Safety
///
/// `dict` points to a live dict, and `iterable` to a live object.
unsafe fn store_pairs(dict: *mut DictObject, iterable: *mut ObjectHeader) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        let made = super::items::objects(iterable);
        if !made.exception.is_null() {
            return made.exception;
        }
        let elements = &*made.value;
        let mut raised = core::ptr::null_mut();
        for number in 0..elements.length {
            let element = super::items::object_at(elements, number);
            let parts = super::items::objects(element);
            if !parts.exception.is_null() {
                typy_rt_decrement(parts.exception.cast());
                raised = sequence_error(number, None);
                break;
            }
            let pair = &*parts.value;
            raised = if pair.length == 2 {
                store(
                    dict,
                    super::items::object_at(pair, 0),
                    super::items::object_at(pair, 1),
                )
            } else {
                sequence_error(number, Some(pair.length))
            };
            typy_rt_decrement(parts.value.cast());
            if !raised.is_null() {
                break;
            }
        }
        typy_rt_decrement(made.value.cast());
        raised
    }
}

/// Returns CPython's error for element `number` of the pairs `dict.update` was given: one of
/// `length` items, or one that is not iterable when `length` is `None`.
fn sequence_error(number: usize, length: Option<usize>) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    let number = i64::try_from(number).unwrap_or(0);
    let Some(length) = length else {
        message.push_str("cannot convert dictionary update sequence element #");
        message.push_number(number);
        message.push_str(" to a sequence");
        return message.raise(ExceptionKind::TypeError);
    };
    message.push_str("dictionary update sequence element #");
    message.push_number(number);
    message.push_str(" has length ");
    message.push_number(i64::try_from(length).unwrap_or(0));
    message.push_str("; 2 is required");
    message.raise(ExceptionKind::ValueError)
}
