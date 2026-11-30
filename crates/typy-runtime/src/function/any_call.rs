//! A call of a value held as `Any`: a function value runs the boxed entry its descriptor names,
//! which binds the arguments as CPython does and converts each to its parameter's type
//! (TYP-25, ADR-0128).

use super::{FunctionDescriptor, FunctionObject, PREFIX, typy_rt_closure_new};
use crate::Raising;
use crate::dict::DictObject;
use crate::exception::ExceptionKind;
use crate::header::{
    BUILTIN_FUNCTION_TYPE_ID, BUILTIN_METHOD_TYPE_ID, BUILTIN_TYPE_FUNCTION_TYPE_ID,
    FUNCTION_TYPE_ID, METHOD_DESCRIPTOR_TYPE_ID, METHOD_TYPE_ID, ObjectHeader, TYPE_TYPE_ID,
};
use crate::list::ListObject;
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};

/// The code of a boxed entry: the function object it runs as, the positional arguments and
/// the keyword arguments, each an object; its result is an object.
type BoxedCode = unsafe extern "C" fn(
    *mut ObjectHeader,
    *mut ListObject,
    *mut DictObject,
) -> Raising<*mut ObjectHeader>;

/// Returns `callee(*arguments, **keywords)` of `callee`, an `Any` value, as an object with a
/// reference of its own, or the exception the call raised; CPython's `TypeError` for a value
/// that cannot be called, `'int' object is not callable`.
///
/// # Safety
///
/// `callee` points to a live object, `arguments` to a live list of open items, and `keywords`
/// to a live dict of `str` keys and open values.
#[unsafe(no_mangle)]
#[allow(
    clippy::cast_ptr_alignment,
    reason = "a function object, a bound method and a built-in keep their descriptor after the header"
)]
pub unsafe extern "C" fn typy_rt_any_call(
    callee: *mut ObjectHeader,
    arguments: *mut ListObject,
    keywords: *mut DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; a function value keeps its immortal descriptor after its
    // header, and a boxed entry's code takes the arguments `BoxedCode` names.
    unsafe {
        let function = matches!(
            (*callee).type_id,
            FUNCTION_TYPE_ID
                | METHOD_TYPE_ID
                | BUILTIN_FUNCTION_TYPE_ID
                | BUILTIN_METHOD_TYPE_ID
                | METHOD_DESCRIPTOR_TYPE_ID
                | BUILTIN_TYPE_FUNCTION_TYPE_ID
                | crate::header::FOREIGN_FUNCTION_TYPE_ID
        );
        let boxed = if function {
            (*(*callee.cast::<FunctionObject>()).descriptor).boxed
        } else if (*callee).type_id == TYPE_TYPE_ID {
            // A class runs its boxed constructor.
            (*callee.cast::<crate::type_object::TypeObject>())
                .call
                .cast::<FunctionDescriptor>()
        } else {
            core::ptr::null()
        };
        if boxed.is_null() {
            return Raising::error(core::ptr::null_mut(), not_callable(callee));
        }
        // A bound method passes its instance first, as a call of the method through its class
        // does.
        if matches!((*callee).type_id, METHOD_TYPE_ID | BUILTIN_METHOD_TYPE_ID) {
            let given = with_receiver(crate::method::instance_of(callee), arguments);
            let result = entry_call(boxed, callee, given, keywords);
            typy_rt_decrement(given.cast());
            return result;
        }
        entry_call(boxed, callee, arguments, keywords)
    }
}

/// Runs the boxed entry `boxed` for `callee`: its code, given a function object of its own
/// whose first capture is `callee` when the entry captures one.
///
/// # Safety
///
/// As for `typy_rt_any_call`; `boxed` is the descriptor of a boxed entry.
unsafe fn entry_call(
    boxed: *const FunctionDescriptor,
    callee: *mut ObjectHeader,
    arguments: *mut ListObject,
    keywords: *mut DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; a boxed entry's code takes the arguments `BoxedCode`
    // names.
    unsafe {
        let code = core::mem::transmute::<*const core::ffi::c_void, BoxedCode>((*boxed).code);
        if (*boxed).captures.is_null() {
            return code(callee, arguments, keywords);
        }
        // The boxed entry of a nested function captures the function object it calls first.
        let entry = captured(boxed, callee);
        let result = code(entry.cast(), arguments, keywords);
        typy_rt_decrement(entry.cast());
        result
    }
}

/// Returns a new list of open items: `receiver`, then each of `arguments`.
///
/// # Safety
///
/// `receiver` points to a live object, and `arguments` to a live list of open items.
unsafe fn with_receiver(
    receiver: *mut ObjectHeader,
    arguments: *mut ListObject,
) -> *mut ListObject {
    let open = crate::list::ItemType::of(crate::list::OPEN_ITEMS, core::ptr::null());
    // SAFETY: the caller's guarantee; the list has room for each item.
    unsafe {
        let length = (*arguments).length;
        let given = crate::list::new_list(open, length + 1);
        crate::list::push_retained(given, receiver.expose_provenance() as u64);
        for index in 0..length {
            crate::list::push_retained(given, (*arguments).item(index));
        }
        given
    }
}

/// Returns a new function object of the boxed entry `boxed` whose first capture is `callee`,
/// which it takes a reference to.
///
/// # Safety
///
/// `boxed` is the descriptor of a boxed entry that captures one function object, and `callee`
/// points to a live object.
unsafe fn captured(
    boxed: *const FunctionDescriptor,
    callee: *mut ObjectHeader,
) -> *mut FunctionObject {
    // SAFETY: the caller's guarantee; the capture lies after the object's prefix.
    unsafe {
        let entry = typy_rt_closure_new(boxed);
        typy_rt_increment(callee);
        crate::tuple::store_field(
            (*boxed).captures,
            (entry.expose_provenance() + PREFIX) as u64,
            0,
            callee.expose_provenance() as u64,
        );
        entry
    }
}

/// Returns CPython's `TypeError` for a call of a value that is not callable.
///
/// # Safety
///
/// `callee` points to a live object.
unsafe fn not_callable(callee: *mut ObjectHeader) -> *mut crate::ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("'");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { crate::type_object::type_of(callee) }.name());
    message.push_str("' object is not callable");
    message.raise(ExceptionKind::TypeError)
}

#[cfg(test)]
mod tests;
