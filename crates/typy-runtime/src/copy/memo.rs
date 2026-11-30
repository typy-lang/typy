//! The memo of a deep copy (LIB-33, ADR-0152): a `dict[int, Any]` from the address of each
//! object copied, as an `int`, to its copy, which keeps the originals alive in a list at the
//! memo's own address, as CPython's `copy` keeps them, so no address is reused while the memo
//! lives.

use crate::dict::DictObject;
use crate::header::{LIST_TYPE_ID, ObjectHeader};
use crate::list::{ItemKind, ItemType, ListObject, OPEN_ITEMS};

/// Returns a new empty memo.
pub(super) fn new() -> *mut DictObject {
    crate::dict::new_dict(ItemType::from(ItemKind::Int), open_items(), 0)
}

/// Returns the type of items of an open type, `Any`.
fn open_items() -> ItemType {
    ItemType::of(OPEN_ITEMS, core::ptr::null())
}

/// Returns the key of `object`, its address as an `int` word, and the key's hash.
fn key(object: *const ObjectHeader) -> (u64, i64) {
    let address = i64::try_from(object.expose_provenance()).unwrap_or(i64::MAX);
    // An address is below 2**62, so it is an inline `int`.
    let word = crate::word::inline(address).unwrap_or(1);
    // SAFETY: an inline word holds no reference.
    let hash = unsafe { crate::hash::int(word) };
    (word.cast_unsigned(), hash)
}

/// Returns the copy the memo holds for `object`, borrowed from the memo, or `None`.
///
/// # Safety
///
/// `memo` points to a live `dict[int, Any]`.
pub(super) unsafe fn find(
    memo: *const DictObject,
    object: *const ObjectHeader,
) -> Option<*mut ObjectHeader> {
    let (key, hash) = key(object);
    // SAFETY: the caller's guarantee; a value of the memo is an object.
    unsafe {
        let position = crate::dict::find(memo, key, hash)?;
        Some(object_at((*memo).value(position)))
    }
}

/// Notes `copy` as the copy of `original`, with a reference of the memo's own to it.
///
/// # Safety
///
/// `memo` points to a live `dict[int, Any]`, and `copy` to a live object.
pub(super) unsafe fn note(
    memo: *mut DictObject,
    original: *const ObjectHeader,
    copy: *mut ObjectHeader,
) {
    let (key, hash) = key(original);
    // SAFETY: the caller's guarantee; an `int` key runs no method of the program.
    unsafe { crate::dict::insert(memo, key, hash, copy.expose_provenance() as u64) };
}

/// Keeps `original` alive with the memo, in the list at the memo's own address, as CPython's
/// `_keep_alive` does; a value there that is no list of objects is left as it is.
///
/// # Safety
///
/// `memo` points to a live `dict[int, Any]`, and `original` to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
pub(super) unsafe fn keep_alive(memo: *mut DictObject, original: *mut ObjectHeader) {
    let (key, hash) = key(memo.cast());
    let item = original.expose_provenance() as u64;
    // SAFETY: the caller's guarantee; the list holds objects, so it takes the original.
    unsafe {
        if let Some(position) = crate::dict::find(memo, key, hash) {
            let kept = object_at((*memo).value(position));
            if (*kept).type_id == LIST_TYPE_ID {
                let list = kept.cast::<ListObject>();
                if (*list).item_type().kind() == ItemKind::Object {
                    crate::list::reserve(list, 1);
                    crate::list::push_retained(list, item);
                }
            }
            return;
        }
        let kept = crate::list::new_list(open_items(), 1);
        crate::list::push_retained(kept, item);
        crate::dict::insert_entry(memo, key, hash, kept.expose_provenance() as u64, false);
    }
}

/// Returns the object whose address is the word `item`.
fn object_at(item: u64) -> *mut ObjectHeader {
    core::ptr::with_exposed_provenance_mut(usize::try_from(item).unwrap_or(0))
}
