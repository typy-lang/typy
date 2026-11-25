//! `isinstance` and `issubclass` of a class or a tuple of classes held as `Any`, read when the
//! program runs as CPython reads them (TYP-25).

use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{ObjectHeader, TUPLE_TYPE_ID, TYPE_TYPE_ID};
use crate::list::ListObject;
use crate::message::MessageBuffer;
use crate::refcount::typy_rt_decrement;
use crate::type_object::{TypeObject, type_of};

/// Returns `isinstance(object, classes)` as the `True` or `False` object, or CPython's
/// `TypeError` for `classes` that is neither a class nor a tuple of classes.
///
/// # Safety
///
/// Both point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_isinstance(
    object: *mut ObjectHeader,
    classes: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe { answered(classes, type_of(object), "isinstance() arg 2") }
}

/// Returns `issubclass(class, classes)` as the `True` or `False` object, or CPython's
/// `TypeError` for a `class` that is not a class, or `classes` that is neither a class nor a
/// tuple of classes.
///
/// # Safety
///
/// Both point to live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_issubclass(
    class: *mut ObjectHeader,
    classes: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; a type object starts with its header.
    unsafe {
        if (*class).type_id != TYPE_TYPE_ID {
            let mut message = MessageBuffer::new();
            message.push_str("issubclass() arg 1 must be a class");
            return Raising::error(
                core::ptr::null_mut(),
                message.raise(ExceptionKind::TypeError),
            );
        }
        answered(classes, &*class.cast::<TypeObject>(), "issubclass() arg 2")
    }
}

/// Returns whether `class` derives from `classes`, as an object, or the `TypeError` for
/// `classes` of another kind, whose argument `which` names.
///
/// # Safety
///
/// `classes` points to a live object.
unsafe fn answered(
    classes: *mut ObjectHeader,
    class: &TypeObject,
    which: &str,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    match unsafe { derives(class, classes, which) } {
        Ok(found) => Raising::ok(crate::boxed::typy_rt_box_bool(found)),
        Err(exception) => Raising::error(core::ptr::null_mut(), exception),
    }
}

/// Returns whether `class`, or the generic class it is a copy of, derives from `classes`, a
/// class or a tuple of classes and of tuples of them.
///
/// # Safety
///
/// `classes` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn derives(
    class: &TypeObject,
    classes: *mut ObjectHeader,
    which: &str,
) -> Result<bool, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; the type ID says how the object is laid out.
    unsafe {
        match (*classes).type_id {
            TYPE_TYPE_ID => {
                let base = &*classes.cast::<TypeObject>();
                let public = class.public;
                Ok(crate::exception::classes::derives_from(class, base)
                    || (!public.is_null()
                        && crate::exception::classes::derives_from(&*public, base)))
            }
            TUPLE_TYPE_ID => {
                let tuple = classes.cast::<ListObject>();
                let item_type = (*tuple).item_type();
                for index in 0..(*tuple).length {
                    let each = item_type.object((*tuple).item(index));
                    let found = derives(class, each, which);
                    typy_rt_decrement(each);
                    if found != Ok(false) {
                        return found;
                    }
                }
                Ok(false)
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str(which);
                message.push_str(" must be a type, a tuple of types, or a union");
                Err(message.raise(ExceptionKind::TypeError))
            }
        }
    }
}

#[cfg(test)]
mod tests;
