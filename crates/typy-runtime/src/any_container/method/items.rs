//! The objects an `Any` method is given in an iterable, gathered into a list of objects, and
//! converted to the items of a collection's kind (TYP-25, ADR-0126).

use crate::Raising;
use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;

/// Returns the type of open items, each an object.
pub(super) fn open() -> ItemType {
    ItemType::of(OPEN_ITEMS, core::ptr::null())
}

/// Returns a new list of the objects `iterable` gives, or the exception going over it raised.
///
/// # Safety
///
/// `iterable` points to a live object.
pub(super) unsafe fn objects(iterable: *mut ObjectHeader) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee; each item is borrowed until the next step.
    unsafe {
        let made = crate::iterator::typy_rt_any_iterator(iterable);
        if !made.exception.is_null() {
            return Raising::error(core::ptr::null_mut(), made.exception);
        }
        let list = crate::list::new_list(open(), 0);
        let raised = loop {
            let stepped =
                crate::iterator::typy_rt_iterator_advance(made.value, crate::word::small(0));
            // A step that raised gives no item, so its exception ends the loop.
            if !stepped.value {
                break stepped.exception;
            }
            crate::list::typy_rt_list_append(
                list,
                crate::iterator::typy_rt_iterator_item(made.value),
            );
        };
        typy_rt_decrement(made.value.cast());
        if raised.is_null() {
            return Raising::ok(list);
        }
        typy_rt_decrement(list.cast());
        Raising::error(core::ptr::null_mut(), raised)
    }
}

/// Returns object `index` of a list of open items, borrowed from it.
///
/// # Safety
///
/// `list` holds open items, and `index` is below its length.
pub(super) unsafe fn object_at(list: &ListObject, index: usize) -> *mut ObjectHeader {
    // SAFETY: the caller's guarantee.
    let item = unsafe { list.item(index) };
    core::ptr::with_exposed_provenance_mut::<ObjectHeader>(usize::try_from(item).unwrap_or(0))
}

/// Returns a new tuple of two objects, whose references it takes over.
///
/// # Safety
///
/// Both point to live objects the caller owns a reference to.
pub(super) unsafe fn pair(
    first: *mut ObjectHeader,
    second: *mut ObjectHeader,
) -> *mut ObjectHeader {
    let tuple = crate::list::new_list(open(), 2);
    // SAFETY: the tuple has room for two items; each reference passes to it.
    unsafe {
        for object in [first, second] {
            crate::list::push_retained(tuple, object.expose_provenance() as u64);
            typy_rt_decrement(object);
        }
        crate::list::typy_rt_tuple_seal(tuple);
    }
    tuple.cast()
}

/// Returns a new list of the objects of `objects` as items of `item_type` for a write, or the
/// first object the kind does not take.
///
/// # Safety
///
/// `objects` holds live open items.
pub(super) unsafe fn taken(
    objects: &ListObject,
    item_type: ItemType,
) -> Result<*mut ListObject, *mut ObjectHeader> {
    let list = crate::list::new_list(item_type, objects.length);
    // SAFETY: the caller's guarantee; each converted item has a reference of its own.
    unsafe {
        for index in 0..objects.length {
            let object = object_at(objects, index);
            let Some(item) = item_type.taken(object) else {
                typy_rt_decrement(list.cast());
                return Err(object);
            };
            crate::list::typy_rt_list_append_moved(list, item);
        }
    }
    Ok(list)
}

/// Returns a new list of the items of `item_type` equal to the objects of `objects`, leaving
/// out each object no item of the kind equals, and whether one was left out.
///
/// # Safety
///
/// `objects` holds live open items.
pub(super) unsafe fn sought(objects: &ListObject, item_type: ItemType) -> (*mut ListObject, bool) {
    let list = crate::list::new_list(item_type, objects.length);
    let mut missing = false;
    // SAFETY: the caller's guarantee; each converted item has a reference of its own.
    unsafe {
        for index in 0..objects.length {
            match item_type.sought(object_at(objects, index)) {
                Some(item) => {
                    crate::list::typy_rt_list_append_moved(list, item);
                    item_type.moved_sought(item);
                }
                None => missing = true,
            }
        }
    }
    (list, missing)
}
