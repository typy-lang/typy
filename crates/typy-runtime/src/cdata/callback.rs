//! Function pointer objects of `CFUNCTYPE` classes (FFI-06, ADR-0165): a callback over the
//! address of the C function the compiler writes for it, the address a call through an
//! object goes to, and the report of an exception a callback raised, which never reaches C.

use super::{CDataClass, CDataObject, held_address, typy_rt_cdata_from_address};
use crate::Raising;
use crate::exception::{ExceptionKind, raise};
use crate::string::StrObject;

/// Returns a new function pointer object of `class` that holds `address`, the C function of
/// a callback.
///
/// # Safety
///
/// `class` is a function pointer class the compiler emitted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_callback(
    class: *const CDataClass,
    address: *mut u8,
) -> *mut CDataObject {
    // SAFETY: the caller's guarantee.
    unsafe { typy_rt_cdata_from_address(class, address) }
}

/// Returns the address a call through `object` goes to, or the `ValueError` a null function
/// pointer raises, where calling it would end the process.
///
/// # Safety
///
/// `object` is a live function pointer object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_function_address(
    object: *mut CDataObject,
) -> Raising<usize> {
    // SAFETY: the caller's guarantee.
    let address = unsafe { held_address(object) };
    if address.is_null() {
        return Raising::error(0, raise(ExceptionKind::ValueError, "NULL pointer access"));
    }
    Raising::ok(address.expose_provenance())
}

/// Writes `exception`, which the function named `name` raised when C called it through the
/// callback at `address`, as CPython 3.15 writes it, then releases it: C gets zero.
///
/// # Safety
///
/// `exception` is a live exception the caller owns, and `name` a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_callback_failed(
    exception: *mut crate::ExceptionObject,
    name: *const StrObject,
    address: *const u8,
) {
    let mut digits = [0_u8; 16];
    let hex = crate::instance::address_digits(address.cast(), &mut digits);
    let mut repr = crate::string::StrBuilder::with_capacity(48);
    crate::function::push_ascii(&mut repr, "<function ");
    // SAFETY: the caller's guarantee.
    unsafe { repr.push_str(name) };
    crate::function::push_ascii(&mut repr, " at 0x");
    crate::function::push_ascii(&mut repr, hex);
    crate::function::push_ascii(&mut repr, ">");
    let repr = repr.finish();
    // SAFETY: the caller's guarantee; the text is the function's own.
    unsafe {
        crate::exception::report_callback(repr, exception);
        crate::refcount::typy_rt_decrement(repr.cast());
        crate::refcount::typy_rt_decrement(exception.cast());
    }
}

#[cfg(test)]
mod tests;
