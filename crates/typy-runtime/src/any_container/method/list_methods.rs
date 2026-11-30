//! The methods of a list and a tuple an `Any` value holds: a value is written as the list's
//! item kind takes it, and looked for by comparing it with each item as `==` does (TYP-25,
//! ADR-0126).

use super::table::{Method, Owner};
use super::{Call, done, failed, integer};
use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject, OPEN_ITEMS, values_equal};
use crate::message::MessageBuffer;

/// Returns the result of `method` of `list`, a list or a tuple as `owner` says, called with
/// `call`.
///
/// # Safety
///
/// `list` points to a live list or tuple, and `call` holds live objects.
pub(super) unsafe fn call(
    method: Method,
    owner: Owner,
    list: *mut ListObject,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let item_type = (*list).item_type();
        match method {
            Method::Append => match item_type.taken(call.given(0)) {
                Some(item) => {
                    crate::list::typy_rt_list_append_moved(list, item);
                    done()
                }
                None => failed(crate::any_container::untaken("list", call.given(0))),
            },
            Method::Extend => extend(list, call.given(0)),
            Method::Insert => insert(list, call.given(0), call.given(1)),
            Method::Remove => match position(list, call.given(0), (0, (*list).length)) {
                Some(index) => {
                    let removed = crate::list::take_out(list, index);
                    item_type.release(removed);
                    done()
                }
                None => failed(not_found("list.remove(x): x not in list")),
            },
            Method::Pop => pop(list, call.argument(0)),
            Method::Clear => {
                crate::list::typy_rt_list_clear(list);
                done()
            }
            Method::Index => index(list, owner, call),
            Method::Count => {
                let length = (*list).length;
                let value = call.given(0);
                let count = (0..length)
                    .filter(|index| position(list, value, (*index, index + 1)).is_some())
                    .count();
                Raising::ok(boxed_int(count))
            }
            Method::Reverse => {
                crate::list::typy_rt_list_reverse(list);
                done()
            }
            Method::Copy => Raising::ok(crate::list::typy_rt_list_copy(list).cast()),
            _ => sort(list, call),
        }
    }
}

/// Appends each item of `iterable` that the list's item kind takes, after the items of a list
/// or a tuple of the same item type in one step.
///
/// # Safety
///
/// `list` points to a live list, and `iterable` to a live object.
unsafe fn extend(list: *mut ListObject, iterable: *mut ObjectHeader) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; a list or a tuple object is laid out as a list.
    unsafe {
        let item_type = (*list).item_type();
        let same = matches!(
            (*iterable).type_id,
            crate::header::LIST_TYPE_ID | crate::header::TUPLE_TYPE_ID
        ) && (*iterable.cast::<ListObject>()).item_type() == item_type;
        if same {
            crate::list::typy_rt_list_extend(list, iterable.cast());
            return done();
        }
        let made = crate::iterator::typy_rt_any_iterator(iterable);
        if !made.exception.is_null() {
            return failed(made.exception);
        }
        let iterator = made.value;
        let raised = loop {
            let stepped =
                crate::iterator::typy_rt_iterator_advance(iterator, crate::word::small(0));
            // A step that raised gives no item, so its exception ends the loop.
            if !stepped.value {
                break stepped.exception;
            }
            let object = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(crate::iterator::typy_rt_iterator_item(iterator)).unwrap_or(0),
            );
            match item_type.taken(object) {
                Some(item) => crate::list::typy_rt_list_append_moved(list, item),
                None => break crate::any_container::untaken("list", object),
            }
        };
        crate::refcount::typy_rt_decrement(iterator.cast());
        if raised.is_null() {
            done()
        } else {
            failed(raised)
        }
    }
}

/// Inserts `value` before position `at`, as `list.insert` clamps it.
///
/// # Safety
///
/// `list` points to a live list, and both objects are live.
unsafe fn insert(
    list: *mut ListObject,
    at: *mut ObjectHeader,
    value: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let index = match integer(at) {
            Ok(index) => index,
            Err(error) => return failed(error),
        };
        match (*list).item_type().taken(value) {
            Some(item) => {
                crate::list::typy_rt_list_insert_moved(list, index, item);
                done()
            }
            None => failed(crate::any_container::untaken("list", value)),
        }
    }
}

/// Removes and returns item `at`, or the last item, as an object.
///
/// # Safety
///
/// `list` points to a live list, and `at` to a live object when given.
unsafe fn pop(list: *mut ListObject, at: Option<*mut ObjectHeader>) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let (index, present) = match at {
            Some(object) => match integer(object) {
                Ok(index) => (index, crate::word::small(1)),
                Err(error) => return failed(error),
            },
            None => (crate::word::small(0), crate::word::small(0)),
        };
        let taken = crate::list::typy_rt_list_pop(list, index, present);
        if !taken.exception.is_null() {
            return failed(taken.exception);
        }
        let item_type = (*list).item_type();
        let object = item_type.object(taken.value);
        item_type.release(taken.value);
        Raising::ok(object)
    }
}

/// Returns `list.index(value, start, stop)` or `tuple.index(...)` as an object, or CPython's
/// `ValueError`.
///
/// # Safety
///
/// `list` points to a live list or tuple, and `call` holds live objects.
unsafe fn index(
    list: *mut ListObject,
    owner: Owner,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let length = (*list).length;
        let mut bounds = [0, length];
        for (slot, bound) in bounds.iter_mut().enumerate() {
            let Some(object) = call.argument(slot + 1) else {
                continue;
            };
            match slice_bound(object, length) {
                Ok(found) => *bound = found,
                Err(error) => return failed(error),
            }
        }
        if let Some(found) = position(list, call.given(0), (bounds[0], bounds[1])) {
            return Raising::ok(boxed_int(found));
        }
        let mut message = MessageBuffer::new();
        message.push_str(owner.name());
        message.push_str(".index(x): x not in ");
        message.push_str(owner.name());
        failed(message.raise(ExceptionKind::ValueError))
    }
}

/// Returns a bound of `index`, clamped to the list as CPython clamps a slice's: a negative one
/// counts from the end; or CPython's `TypeError` for an object that is no integer.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn slice_bound(
    object: *mut ObjectHeader,
    length: usize,
) -> Result<usize, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee.
    let Some(word) = (unsafe { crate::boxed::int_word(object) }) else {
        let mut message = MessageBuffer::new();
        message.push_str("slice indices must be integers or have an __index__ method");
        return Err(message.raise(ExceptionKind::TypeError));
    };
    let length = i64::try_from(length).unwrap_or(i64::MAX);
    // A large integer lies past either end.
    let value = if crate::word::is_inline(word) {
        crate::word::inline_value(word)
    // SAFETY: a word that is not inline points to a live large integer.
    } else if unsafe { crate::int::is_negative(word) } {
        i64::MIN
    } else {
        i64::MAX
    };
    let bound = if value < 0 {
        (value + length).max(0)
    } else {
        value.min(length)
    };
    Ok(usize::try_from(bound).unwrap_or(0))
}

/// Returns the first position in `range` whose item equals `value`, as `==` compares them.
///
/// # Safety
///
/// `list` points to a live list, and `value` to a live object.
unsafe fn position(
    list: *mut ListObject,
    value: *mut ObjectHeader,
    (start, stop): (usize, usize),
) -> Option<usize> {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let held = value.expose_provenance() as u64;
    // SAFETY: the caller's guarantee; each position is below the length.
    unsafe {
        let item_type = (*list).item_type();
        (start..stop.min((*list).length))
            .find(|index| values_equal(open, held, item_type, (*list).item(*index)))
    }
}

/// Sorts the list in place, reversed when the keyword `reverse` is true, which CPython 3.12
/// and later read by its truth, with CPython's `TypeError` for items that do not order.
///
/// # Safety
///
/// `list` points to a live list, and `call` holds live objects.
unsafe fn sort(list: *mut ListObject, call: &Call<'_>) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let reverse = call.keyword(b"reverse").is_some_and(|object| truth(object));
        crate::list::typy_rt_list_sort(list, crate::word::small(usize::from(reverse)));
        let raised = crate::slot::or_pending(core::ptr::null_mut());
        if raised.is_null() {
            done()
        } else {
            failed(raised)
        }
    }
}

/// Sorts a list an `Any` value holds by `keys`, the key of each item in order, which the
/// program computed, reversed when the object `reverse` is true, and returns `None`, or
/// CPython's `TypeError` for keys that do not order. A list whose length changed while its
/// keys were computed raises CPython's `ValueError`, `list modified during sort` (TYP-25).
///
/// # Safety
///
/// `list` points to a live list, and `reverse` and `keys` to live objects, `keys` a list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_sort_keyed(
    list: *mut ObjectHeader,
    reverse: *mut ObjectHeader,
    keys: *const ListObject,
) -> Raising<*mut ObjectHeader> {
    let list = list.cast::<ListObject>();
    // SAFETY: the caller's guarantee.
    unsafe {
        if (*keys).length != (*list).length {
            let mut message = MessageBuffer::new();
            message.push_str("list modified during sort");
            return failed(message.raise(ExceptionKind::ValueError));
        }
        let reverse = crate::word::small(usize::from(truth(reverse)));
        crate::list::typy_rt_list_sort_keyed(list, keys, reverse);
        let raised = crate::slot::or_pending(core::ptr::null_mut());
        if raised.is_null() {
            done()
        } else {
            failed(raised)
        }
    }
}

/// Returns the truth of an object, as `bool()` gives it.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn truth(object: *mut ObjectHeader) -> bool {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    // SAFETY: the caller's guarantee.
    unsafe { open.is_true(object.expose_provenance() as u64) }
}

/// Returns `value` as a boxed `int`.
fn boxed_int(value: usize) -> *mut ObjectHeader {
    // SAFETY: a small word is inline.
    unsafe { crate::boxed::typy_rt_box_int(crate::word::small(value)) }
}

/// Returns CPython's `ValueError` with `text`.
fn not_found(text: &str) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str(text);
    message.raise(ExceptionKind::ValueError)
}
