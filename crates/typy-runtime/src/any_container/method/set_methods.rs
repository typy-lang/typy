//! The methods of a set an `Any` value holds: each argument's items are gathered as objects,
//! checked to be hashable, and converted to the set's item kind, taken for a write and sought
//! for a lookup (TYP-25, ADR-0126).

use super::items::{object_at, objects, open, sought, taken};
use super::table::Method;
use super::{Call, done, failed};
use crate::Raising;
use crate::any_container::{unhashable, untaken};
use crate::header::{ObjectHeader, SET_TYPE_ID};
use crate::list::{ItemType, ListObject};
use crate::refcount::typy_rt_decrement;
use crate::set::SetObject;

/// Returns the result of `method` of `set`, called with `call`.
///
/// # Safety
///
/// `set` points to a live set, and `call` holds live objects.
pub(super) unsafe fn call(
    method: Method,
    set: *mut SetObject,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let item_type = (*set).item_type();
        match method {
            Method::Add => {
                let value = call.given(0);
                let refused = unhashable(value, "set element");
                if !refused.is_null() {
                    return failed(refused);
                }
                match item_type.taken(value) {
                    Some(item) => {
                        crate::set::typy_rt_set_add_moved(set, item);
                        done()
                    }
                    None => failed(untaken("set", value)),
                }
            }
            Method::Remove | Method::Discard => {
                remove(set, call.given(0), method == Method::Remove)
            }
            Method::Pop => {
                let removed = crate::set::typy_rt_set_pop(set);
                if !removed.exception.is_null() {
                    return failed(removed.exception);
                }
                let object = item_type.object(removed.value);
                item_type.release(removed.value);
                Raising::ok(object)
            }
            Method::Clear => {
                crate::set::typy_rt_set_clear(set);
                done()
            }
            Method::Copy => Raising::ok(crate::set::typy_rt_set_copy(set).cast()),
            Method::Union => union(set, call),
            Method::SymmetricDifference => symmetric(set, call.given(0)),
            Method::Update | Method::SymmetricDifferenceUpdate => updated(set, method, call),
            Method::Intersection | Method::Difference | Method::IntersectionUpdate => {
                narrowed(set, method, call)
            }
            Method::DifferenceUpdate => subtracted(set, call),
            _ => related(set, method, call.given(0)),
        }
    }
}

/// Removes the item equal to `value`; when `strict`, one that is missing raises CPython's
/// `KeyError`. A set is looked for as the `frozenset` CPython makes of it, which no set holds
/// in TyPy.
///
/// # Safety
///
/// `set` points to a live set, and `value` to a live object.
unsafe fn remove(
    set: *mut SetObject,
    value: *mut ObjectHeader,
    strict: bool,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let item_type = (*set).item_type();
        let item = if (*value).type_id == SET_TYPE_ID {
            None
        } else {
            let refused = unhashable(value, "set element");
            if !refused.is_null() {
                return failed(refused);
            }
            item_type.sought(value)
        };
        let raised = match item {
            Some(item) if strict => {
                let raised = crate::set::typy_rt_set_remove(set, item);
                item_type.release_sought(item);
                raised
            }
            Some(item) => {
                crate::set::typy_rt_set_discard(set, item);
                item_type.release_sought(item);
                core::ptr::null_mut()
            }
            None if strict => crate::exception::key_error(open(), value.expose_provenance() as u64),
            None => core::ptr::null_mut(),
        };
        if raised.is_null() {
            done()
        } else {
            failed(raised)
        }
    }
}

/// Returns a new list of the objects `iterable` gives, each checked to be hashable, or the
/// exception going over it or hashing raised.
///
/// # Safety
///
/// `iterable` points to a live object.
unsafe fn elements(iterable: *mut ObjectHeader) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let made = objects(iterable);
        if made.value.is_null() {
            return made;
        }
        let list = &*made.value;
        for index in 0..list.length {
            let refused = unhashable(object_at(list, index), "set element");
            if !refused.is_null() {
                typy_rt_decrement(made.value.cast());
                return Raising::error(core::ptr::null_mut(), refused);
            }
        }
        made
    }
}

/// Returns a new set of the items of `set` as objects, open items that take any value.
///
/// # Safety
///
/// `set` points to a live set.
unsafe fn opened(set: *const SetObject) -> *mut SetObject {
    let made = crate::set::typy_rt_set_new(
        crate::word::small(usize::try_from(open().code()).unwrap_or(0)),
        0,
    );
    // SAFETY: the caller's guarantee; each object is released once the set holds it.
    unsafe {
        let item_type = (*set).item_type();
        for slot in (*set).active() {
            let object = item_type.object((*set).item(slot));
            crate::set::typy_rt_set_add(made, object.expose_provenance() as u64);
            typy_rt_decrement(object);
        }
    }
    made
}

/// Returns `set.union(*others)`: the set's own items kind when it takes every item of the
/// others, and open items otherwise.
///
/// # Safety
///
/// `set` points to a live set, and `call` holds live objects.
unsafe fn union(set: *mut SetObject, call: &Call<'_>) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let mut result = crate::set::typy_rt_set_copy(set);
        for index in 0..call.arguments.len() {
            let gathered = elements(call.given(index));
            if gathered.value.is_null() {
                typy_rt_decrement(result.cast());
                return failed(gathered.exception);
            }
            let items = if let Ok(items) = taken(&*gathered.value, (*result).item_type()) {
                items
            } else {
                // An item the set's kind does not take makes the union one of open items.
                let wider = opened(result);
                typy_rt_decrement(result.cast());
                result = wider;
                crate::refcount::typy_rt_increment(gathered.value.cast());
                gathered.value
            };
            crate::set::typy_rt_set_extend(result, items.expose_provenance() as u64, 0);
            typy_rt_decrement(items.cast());
            typy_rt_decrement(gathered.value.cast());
        }
        Raising::ok(result.cast())
    }
}

/// Returns `set.symmetric_difference(other)`, of open items when the set's kind does not take
/// every item of `other`.
///
/// # Safety
///
/// `set` points to a live set, and `other` to a live object.
unsafe fn symmetric(set: *mut SetObject, other: *mut ObjectHeader) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let gathered = elements(other);
        if gathered.value.is_null() {
            return failed(gathered.exception);
        }
        let result = if let Ok(items) = taken(&*gathered.value, (*set).item_type()) {
            let result = crate::set::typy_rt_set_symmetric(set, items.expose_provenance() as u64);
            typy_rt_decrement(items.cast());
            result
        } else {
            let wider = opened(set);
            let result =
                crate::set::typy_rt_set_symmetric(wider, gathered.value.expose_provenance() as u64);
            typy_rt_decrement(wider.cast());
            result
        };
        typy_rt_decrement(gathered.value.cast());
        Raising::ok(result.cast())
    }
}

/// Adds each item of every argument, or with `symmetric_difference_update` keeps the items in
/// exactly one of the set and the argument; an item the set's kind does not take raises the
/// `TypeError` of a write through `Any`.
///
/// # Safety
///
/// `set` points to a live set, and `call` holds live objects.
unsafe fn updated(
    set: *mut SetObject,
    method: Method,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        for index in 0..call.arguments.len() {
            let gathered = elements(call.given(index));
            if gathered.value.is_null() {
                return failed(gathered.exception);
            }
            let items = match taken(&*gathered.value, (*set).item_type()) {
                Ok(items) => items,
                Err(object) => {
                    let error = untaken("set", object);
                    typy_rt_decrement(gathered.value.cast());
                    return failed(error);
                }
            };
            typy_rt_decrement(gathered.value.cast());
            let address = items.expose_provenance() as u64;
            if method == Method::Update {
                crate::set::typy_rt_set_extend(set, address, 0);
            } else {
                crate::set::typy_rt_set_toggle(set, address);
            }
            typy_rt_decrement(items.cast());
        }
        done()
    }
}

/// Returns the items of each argument that the set's kind holds, as a new list of its items,
/// leaving out values no item equals, and whether one was left out.
///
/// # Safety
///
/// `item_type` is the set's item type, and `other` points to a live object.
unsafe fn lookups(
    item_type: ItemType,
    other: *mut ObjectHeader,
) -> Result<(*mut ListObject, bool), *mut crate::exception::ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let gathered = elements(other);
        if gathered.value.is_null() {
            return Err(gathered.exception);
        }
        let found = sought(&*gathered.value, item_type);
        typy_rt_decrement(gathered.value.cast());
        Ok(found)
    }
}

/// Returns `set.intersection(*others)` or `set.difference(*others)`, a new set of the set's
/// items, or with `intersection_update` keeps those items in the set.
///
/// # Safety
///
/// `set` points to a live set, and `call` holds live objects.
unsafe fn narrowed(
    set: *mut SetObject,
    method: Method,
    call: &Call<'_>,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let item_type = (*set).item_type();
        let mut result = crate::set::typy_rt_set_copy(set);
        for index in 0..call.arguments.len() {
            let (items, _) = match lookups(item_type, call.given(index)) {
                Ok(found) => found,
                Err(error) => {
                    typy_rt_decrement(result.cast());
                    return failed(error);
                }
            };
            let address = items.expose_provenance() as u64;
            let next = if method == Method::Difference {
                crate::set::typy_rt_set_subtract(result, address)
            } else {
                crate::set::typy_rt_set_intersect(result, address)
            };
            typy_rt_decrement(items.cast());
            typy_rt_decrement(result.cast());
            result = next;
        }
        if method != Method::IntersectionUpdate {
            return Raising::ok(result.cast());
        }
        crate::set::typy_rt_set_replace(set, result);
        typy_rt_decrement(result.cast());
        done()
    }
}

/// Removes from the set each item every argument holds (`difference_update`).
///
/// # Safety
///
/// `set` points to a live set, and `call` holds live objects.
unsafe fn subtracted(set: *mut SetObject, call: &Call<'_>) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        for index in 0..call.arguments.len() {
            let (items, _) = match lookups((*set).item_type(), call.given(index)) {
                Ok(found) => found,
                Err(error) => return failed(error),
            };
            crate::set::typy_rt_set_remove_all(set, items.expose_provenance() as u64);
            typy_rt_decrement(items.cast());
        }
        done()
    }
}

/// Returns `issubset`, `issuperset` or `isdisjoint` of the set and `other` as a `bool`
/// object; a value of `other` no item of the set equals makes it no superset.
///
/// # Safety
///
/// `set` points to a live set, and `other` to a live object.
unsafe fn related(
    set: *mut SetObject,
    method: Method,
    other: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let (items, missing) = match lookups((*set).item_type(), other) {
            Ok(found) => found,
            Err(error) => return failed(error),
        };
        let code = match method {
            Method::IsSubset => 0,
            Method::IsSuperset => 1,
            _ => 2,
        };
        let answer = !(missing && method == Method::IsSuperset)
            && crate::set::typy_rt_set_relation(
                set,
                items.expose_provenance() as u64,
                crate::word::small(code),
            );
        typy_rt_decrement(items.cast());
        Raising::ok(crate::boxed::typy_rt_box_bool(answer))
    }
}
