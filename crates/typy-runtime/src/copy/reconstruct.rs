//! Copies of objects of the program's classes (LIB-33, ADR-0152): a new object of the class,
//! made without `__init__`, whose attributes are the original's, or their deep copies, as
//! CPython's `_reconstruct` sets `__dict__`; then the items of a dict or a list the class
//! derives from, set as the built-in sets them.

use super::{Copied, Deep, raised};
use crate::ExceptionObject;
use crate::dict::DictObject;
use crate::exception::PREFIX as EXCEPTION_PREFIX;
use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject};
use crate::refcount::typy_rt_decrement;
use crate::tuple::TupleType;

/// The bytes before an instance's attributes: its header and its class.
const INSTANCE_PREFIX: usize = core::mem::size_of::<crate::instance::InstanceObject>();

/// Returns a copy of an instance, noted in the memo of a deep copy before its attributes are
/// copied.
///
/// # Safety
///
/// `object` points to a live instance.
pub(super) unsafe fn instance(object: *mut ObjectHeader, deep: Option<&mut Deep>) -> Copied {
    // SAFETY: the caller's guarantee; the class lays out the attributes after the prefix.
    unsafe {
        let class = crate::instance::class_of(object.cast());
        let copy = crate::instance::typy_rt_instance_new(class).cast::<ObjectHeader>();
        attributes(class.fields, (object, copy), INSTANCE_PREFIX, deep)
    }
}

/// Returns a copy of an exception: a new exception of its class with its arguments, deep
/// copies of them for a deep copy before the copy is noted in the memo, then its class's
/// attributes. It has no traceback, cause or context, as CPython's copy has none.
///
/// # Safety
///
/// `exception` points to a live exception.
pub(super) unsafe fn exception(
    exception: *mut ExceptionObject,
    mut deep: Option<&mut Deep>,
) -> Copied {
    // SAFETY: the caller's guarantee; the arguments of the copy hold references of their own.
    unsafe {
        let copy = crate::exception::copied(exception);
        let arguments = (*copy).arguments;
        if let Some(deep) = deep.as_deref_mut()
            && !arguments.is_null()
        {
            let layout = ItemType::tuple((*copy).arguments_type);
            let address = arguments.expose_provenance() as u64;
            if let Err(error) = deep.in_place(layout, address) {
                typy_rt_decrement(copy.cast());
                return Err(error);
            }
        }
        let fields = (*copy).class().fields;
        attributes(
            fields,
            (exception.cast(), copy.cast()),
            EXCEPTION_PREFIX,
            deep,
        )
    }
}

/// Returns a copy of a list of a class derived from `list`: its attributes, then its items.
///
/// # Safety
///
/// `list` points to a live list of a class derived from `list`.
pub(super) unsafe fn derived_list(list: *mut ListObject, mut deep: Option<&mut Deep>) -> Copied {
    // SAFETY: the caller's guarantee; the class lays out the attributes after the list.
    unsafe {
        let class = (*list).class;
        let empty = crate::list::new_list((*list).item_type(), 0);
        let copy = crate::derived::typy_rt_list_derive(empty, class);
        let prefix = core::mem::size_of::<ListObject>();
        let made = attributes(
            (*class).fields,
            (list.cast(), copy.cast()),
            prefix,
            deep.as_deref_mut(),
        )?;
        let items = if let Some(deep) = deep {
            deep.items_into(list, copy)
        } else {
            crate::list::typy_rt_list_extend(copy, list);
            Ok(())
        };
        finished(made, items)
    }
}

/// Returns a copy of a dict of a class derived from `dict`: its attributes, then its entries,
/// each key copied before its value.
///
/// # Safety
///
/// `dict` points to a live dict of a class derived from `dict`.
pub(super) unsafe fn derived_dict(dict: *mut DictObject, mut deep: Option<&mut Deep>) -> Copied {
    // SAFETY: the caller's guarantee; the class lays out the attributes after the dict.
    unsafe {
        let source = &*dict;
        let class = source.class;
        let empty = crate::dict::new_dict(source.key_type(), source.value_type(), 0);
        let copy = crate::derived::typy_rt_dict_derive(empty, class);
        let prefix = core::mem::size_of::<DictObject>();
        let made = attributes(
            (*class).fields,
            (dict.cast(), copy.cast()),
            prefix,
            deep.as_deref_mut(),
        )?;
        let entries = if let Some(deep) = deep {
            deep.entries_into(dict, copy, false)
        } else {
            crate::dict::typy_rt_dict_update(copy, dict.expose_provenance() as u64);
            raised()
        };
        finished(made, entries)
    }
}

/// Copies the attributes laid out by `fields` after `prefix` bytes from `original` into
/// `copy`, whose attributes are zero, each with a reference of its own; a deep copy notes the
/// copy in the memo first, then replaces each attribute by its deep copy. Returns the copy, or
/// the exception, with the copy released.
///
/// # Safety
///
/// Both objects are live and lay out their attributes by `fields`, which is null for a class
/// of the runtime, which has none; `copy` is the caller's to give up.
unsafe fn attributes(
    fields: *const TupleType,
    (original, copy): (*mut ObjectHeader, *mut ObjectHeader),
    prefix: usize,
    deep: Option<&mut Deep>,
) -> Copied {
    // SAFETY: the caller's guarantee; the two blocks of attributes do not overlap.
    unsafe {
        if let Some(deep) = deep {
            deep.note(original, copy);
            if fields.is_null() {
                return Ok(copy);
            }
            let to = copy_attributes(fields, (original, copy), prefix);
            if let Err(error) = deep.in_place(ItemType::tuple(fields), to) {
                typy_rt_decrement(copy);
                return Err(error);
            }
        } else if !fields.is_null() {
            copy_attributes(fields, (original, copy), prefix);
        }
        Ok(copy)
    }
}

/// Copies the bytes of the attributes from `original` into `copy` and retains what they hold;
/// returns the address of the copy's attributes.
///
/// # Safety
///
/// As for `attributes`, with `fields` not null.
unsafe fn copy_attributes(
    fields: *const TupleType,
    (original, copy): (*mut ObjectHeader, *mut ObjectHeader),
    prefix: usize,
) -> u64 {
    // SAFETY: the caller's guarantee.
    unsafe {
        let size = usize::try_from((*fields).size).unwrap_or(0);
        let from = original.cast::<u8>().add(prefix);
        let to = copy.cast::<u8>().add(prefix);
        core::ptr::copy_nonoverlapping(from, to, size);
        let address = to.expose_provenance() as u64;
        crate::tuple::retain(fields, address);
        address
    }
}

/// Returns the copy once its items are set, or the exception, with the copy released.
///
/// # Safety
///
/// `copy` points to a live object the caller gives up on an exception.
pub(super) unsafe fn finished(
    copy: *mut ObjectHeader,
    items: Result<(), *mut ExceptionObject>,
) -> Copied {
    match items {
        Ok(()) => Ok(copy),
        Err(error) => {
            // SAFETY: the caller's guarantee.
            unsafe { typy_rt_decrement(copy) };
            Err(error)
        }
    }
}
