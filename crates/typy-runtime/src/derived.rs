//! Instances of classes derived from `dict` or `list` (CLS-48, ADR-0143): a dict or a list
//! object that names its class, with the class's attributes after it, laid out as the tuple the
//! class's type object describes.

#[cfg(test)]
mod tests;

use crate::allocator::reallocate;
use crate::dict::DictObject;
use crate::header::ObjectHeader;
use crate::list::ListObject;
use crate::type_object::TypeObject;

/// Returns `dict`, a new empty dict that no other object holds, grown to hold the attributes
/// of `class` after it, each zero, and naming `class`; the address may change.
///
/// # Safety
///
/// `dict` is a dict `typy_rt_dict_new` returned and nothing else holds, and `class` points to
/// the immortal type object of a class derived from `dict`, with the descriptor of its
/// attributes.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "malloc returns memory aligned for every type"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_dict_derive(
    dict: *mut DictObject,
    class: *const TypeObject,
) -> *mut DictObject {
    let prefix = core::mem::size_of::<DictObject>();
    // SAFETY: the caller's guarantee.
    unsafe {
        let grown = grow(dict.cast(), prefix, class).cast::<DictObject>();
        (*grown).class = class;
        grown
    }
}

/// Returns `list`, a new empty list that no other object holds, grown to hold the attributes
/// of `class` after it, each zero, and naming `class`; the address may change.
///
/// # Safety
///
/// As for `typy_rt_dict_derive`, of a list `typy_rt_list_new` returned and a class derived
/// from `list`.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "malloc returns memory aligned for every type"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_list_derive(
    list: *mut ListObject,
    class: *const TypeObject,
) -> *mut ListObject {
    let prefix = core::mem::size_of::<ListObject>();
    // SAFETY: the caller's guarantee.
    unsafe {
        let grown = grow(list.cast(), prefix, class).cast::<ListObject>();
        (*grown).class = class;
        grown
    }
}

/// Returns `object`, of `prefix` bytes, reallocated with room for the attributes of `class`
/// after it, each zero.
///
/// # Safety
///
/// `object` came from the allocator and nothing else holds it; `class` has a descriptor.
unsafe fn grow(object: *mut u8, prefix: usize, class: *const TypeObject) -> *mut u8 {
    // SAFETY: the caller's guarantee.
    unsafe {
        let size = usize::try_from((*(*class).fields).size).unwrap_or(0);
        let grown = reallocate(object, prefix + size);
        core::ptr::write_bytes(grown.add(prefix), 0, size);
        grown
    }
}

/// Releases the attributes of `object`, an object of `prefix` bytes, when `class` names the
/// class it is an instance of; a dict or a list of no class has none.
///
/// # Safety
///
/// `object` is live, and its attributes, when `class` is not null, are laid out as `class`
/// describes after `prefix` bytes.
pub(crate) unsafe fn release_attributes(
    object: *mut ObjectHeader,
    prefix: usize,
    class: *const TypeObject,
) {
    if class.is_null() {
        return;
    }
    // SAFETY: the caller's guarantee.
    unsafe {
        let address = (object.cast::<u8>().expose_provenance() + prefix) as u64;
        crate::tuple::release((*class).fields, address);
    }
}
