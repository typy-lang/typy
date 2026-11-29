//! `copy.copy` and `copy.deepcopy` of a value of any type (LIB-33, ADR-0152): the functions
//! `_typy.copy` and `_typy.deepcopy`, which read an object's header, the kinds of the items it
//! holds and its class's layout, in the order of CPython 3.15's `copy`. A value the program
//! holds by value, such as an `int` or a fixed tuple, comes boxed as an object.

mod deep;
mod memo;
mod reconstruct;
#[cfg(test)]
mod tests;

pub(crate) use deep::Deep;

use crate::Raising;
use crate::dict::DictObject;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{
    BYTEARRAY_TYPE_ID, CDATA_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, EXCEPTION_TYPE_ID,
    GENERATOR_TYPE_ID, INSTANCE_TYPE_ID, ITERATOR_TYPE_ID, LIST_TYPE_ID, METHOD_TYPE_ID,
    MODULE_TYPE_ID, ObjectHeader, SET_TYPE_ID, TEXT_FILE_TYPE_ID, TRACEBACK_TYPE_ID,
    VERSION_INFO_TYPE_ID,
};
use crate::list::ListObject;
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::type_object::{TypeObject, type_of};

/// What a copy gives: the copy, with a reference of its own, or the exception it raised.
pub(crate) type Copied = Result<*mut ObjectHeader, *mut ExceptionObject>;

/// `copy(value: object) -> object`: a shallow copy of `value`, as `copy.copy` makes it.
///
/// # Safety
///
/// `value` points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_copy(
    value: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    raising(unsafe { shallow(value) })
}

/// `deepcopy(value: object, memo: dict[int, Any] | None) -> object`: a deep copy of `value`,
/// as `copy.deepcopy` makes it, noting each copy in `memo`, or in a memo of its own when
/// `memo` is null, `None`.
///
/// # Safety
///
/// `value` points to a live object, and `memo` is null or points to a live `dict[int, Any]`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_deepcopy(
    value: *mut ObjectHeader,
    memo: *mut DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let mut deep = Deep::new(memo);
        let copy = deep.object(value);
        deep.finish();
        raising(copy)
    }
}

/// Returns a copy as a runtime function that may raise returns it.
fn raising(copy: Copied) -> Raising<*mut ObjectHeader> {
    match copy {
        Ok(value) => Raising::ok(value),
        Err(exception) => Raising::error(core::ptr::null_mut(), exception),
    }
}

/// Returns what a slot of a class gives as a copy.
fn slot_result(made: Raising<*mut ObjectHeader>) -> Copied {
    if made.exception.is_null() {
        Ok(made.value)
    } else {
        Err(made.exception)
    }
}

/// Returns a shallow copy of `object`, as `copy.copy` makes it: the object itself when it is
/// atomic, a copy of a list, a dict, a set or a `bytearray`, the result of its class's
/// `__copy__`, or a new object of its class whose parts are the original's.
///
/// # Safety
///
/// `object` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
pub(crate) unsafe fn shallow(object: *mut ObjectHeader) -> Copied {
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        if let Some(copy) = program_class(object).and_then(|class| class.copy) {
            return slot_result(copy(object));
        }
        match (*object).type_id {
            LIST_TYPE_ID => {
                let list = object.cast::<ListObject>();
                if (*list).class.is_null() {
                    Ok(crate::list::typy_rt_list_copy(list).cast())
                } else {
                    reconstruct::derived_list(list, None)
                }
            }
            DICT_TYPE_ID => {
                let dict = object.cast::<DictObject>();
                if (*dict).class.is_null() {
                    let copy = crate::dict::typy_rt_dict_copy(dict);
                    pending_or(copy.cast())
                } else {
                    reconstruct::derived_dict(dict, None)
                }
            }
            SET_TYPE_ID => Ok(crate::set::typy_rt_set_copy(object.cast()).cast()),
            BYTEARRAY_TYPE_ID => Ok(crate::bytearray::typy_rt_bytearray_copy(object.cast()).cast()),
            INSTANCE_TYPE_ID => reconstruct::instance(object, None),
            EXCEPTION_TYPE_ID => reconstruct::exception(object.cast(), None),
            METHOD_TYPE_ID => Ok(crate::method::bound_to(
                object,
                crate::method::instance_of(object),
            )),
            CDATA_TYPE_ID => crate::cdata::copied(object),
            crate::header::FOREIGN_LIBRARY_TYPE_ID => Ok(crate::cdata::library::copied(object)),
            crate::header::FOREIGN_FUNCTION_TYPE_ID => Err(crate::cdata::library::not_copied()),
            ITERATOR_TYPE_ID => crate::iterator::copied(object.cast(), None),
            _ => uncopied(object),
        }
    }
}

/// Returns `object` itself, with a reference of its own, for an atomic object, or the
/// `TypeError` CPython raises for an object that cannot be copied: a generator, a view of a
/// dict, a file, a module, a traceback or `sys.version_info`.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn uncopied(object: *mut ObjectHeader) -> Copied {
    // SAFETY: the caller's guarantee.
    let type_id = unsafe { (*object).type_id };
    let (prefix, suffix) = match type_id {
        GENERATOR_TYPE_ID | DICT_VIEW_TYPE_ID | MODULE_TYPE_ID | TRACEBACK_TYPE_ID => {
            ("cannot pickle '", "' object")
        }
        TEXT_FILE_TYPE_ID => ("cannot pickle '", "' instances"),
        VERSION_INFO_TYPE_ID => ("cannot create '", "' instances"),
        _ => {
            // SAFETY: the caller's guarantee.
            unsafe { typy_rt_increment(object) };
            return Ok(object);
        }
    };
    let mut message = MessageBuffer::new();
    message.push_str(prefix);
    if type_id == VERSION_INFO_TYPE_ID {
        message.push_str("sys.");
    }
    // SAFETY: the caller's guarantee; the object is one of the types `type_of` names.
    message.push_str(unsafe { type_of(object) }.name());
    message.push_str(suffix);
    Err(message.raise(ExceptionKind::TypeError))
}

/// Returns the class of the program `object` is an instance of: an instance's, an
/// exception's, or that of a dict or a list of a class derived from it; `None` for every other
/// object.
///
/// # Safety
///
/// `object` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn program_class(object: *mut ObjectHeader) -> Option<&'static TypeObject> {
    // SAFETY: the caller's guarantee; a class is immortal.
    unsafe {
        match (*object).type_id {
            INSTANCE_TYPE_ID | EXCEPTION_TYPE_ID => Some(type_of(object)),
            LIST_TYPE_ID => (*object.cast::<ListObject>()).class.as_ref(),
            DICT_TYPE_ID => (*object.cast::<DictObject>()).class.as_ref(),
            _ => None,
        }
    }
}

/// Returns the exception a method of a key's class raised while a dict or a set was filled,
/// which the copy raises in its place (CLS-22).
fn raised() -> Result<(), *mut ExceptionObject> {
    if crate::slot::pending() {
        Err(crate::slot::typy_rt_slot_raised())
    } else {
        Ok(())
    }
}

/// Returns `made`, or the exception a method of a key's class raised while it was made, with
/// `made` released.
///
/// # Safety
///
/// `made` points to a live object the caller gives up when an exception is pending.
unsafe fn pending_or(made: *mut ObjectHeader) -> Copied {
    raised().map(|()| made).inspect_err(|_| {
        // SAFETY: the caller's guarantee.
        unsafe { typy_rt_decrement(made) };
    })
}
