//! Libraries a `ctypes` declaration loads, and their C functions held as values: a library is
//! a `CDLL` object the compiler emits once, and a C function a function object of type
//! `_FuncPtr`, each written as CPython writes it (FFI-09, ADR-0164).

use crate::Raising;
use crate::exception::{ExceptionKind, raise};
use crate::header::{FOREIGN_LIBRARY_TYPE_ID, ObjectHeader};
use crate::string::{StrBuilder, StrObject};
use crate::type_object::{OBJECT, TypeObject};

/// A library: the header, then the name its declaration gives, or null for `CDLL(None)`.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct LibraryObject {
    header: ObjectHeader,
    name: *const StrObject,
}

/// Returns the library behind a header whose type is a library's.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "a library is a static the compiler aligns for its pointers, or the allocator's"
)]
const fn as_library(object: *mut ObjectHeader) -> *mut LibraryObject {
    object.cast()
}

/// The type `_FuncPtr`, of a C function held as a value, laid out as a function object whose
/// code makes the call.
#[unsafe(export_name = "typy_rt_type_foreign_function")]
pub(crate) static FOREIGN_FUNCTION: TypeObject = TypeObject {
    // A `Callable` the checker accepts as a key is hashed without a test, so a C function
    // hashes by its object, where CPython raises `TypeError` (ADR-0164).
    hash: Some(crate::instance::typy_rt_identity_hash),
    repr: Some(foreign_function_repr),
    module: "ctypes".as_ptr(),
    module_length: 6,
    ..TypeObject::new("_FuncPtr", &raw const OBJECT)
};

/// Writes a C function as CPython writes a `_FuncPtr`: `<_FuncPtr object at 0x...>`.
unsafe extern "C" fn foreign_function_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    Raising::ok(crate::instance::object_text(object, "", "_FuncPtr"))
}

/// Writes a library as CPython's `CDLL.__repr__` does: `<CDLL 'name', handle ... at 0x...>`.
/// A library is linked when the program is built and has no handle of its own, so the handle
/// written is the object's address.
///
/// # Safety
///
/// `object` is a live library.
pub(super) unsafe extern "C" fn library_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    let mut digits = [0_u8; 16];
    let address = crate::instance::address_digits(object, &mut digits);
    let mut text = StrBuilder::with_capacity(48);
    crate::function::push_ascii(&mut text, "<CDLL '");
    // SAFETY: the caller's guarantee; a library's name is an immortal string.
    unsafe {
        let name = (*as_library(object)).name;
        if name.is_null() {
            crate::function::push_ascii(&mut text, "None");
        } else {
            text.push_str(name);
        }
    }
    for part in ["', handle ", address, " at 0x", address, ">"] {
        crate::function::push_ascii(&mut text, part);
    }
    Raising::ok(text.finish())
}

/// Returns `library._name`: the name the declaration gives, or null for `None`.
///
/// # Safety
///
/// `library` is a live library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_library_name(
    library: *mut ObjectHeader,
) -> *const StrObject {
    // SAFETY: the caller's guarantee; the name is immortal, so it is not counted.
    unsafe { (*as_library(library)).name }
}

/// Returns `copy.copy` of a library: a new object of the same library, as CPython copies a
/// `CDLL` object with the functions it has read.
///
/// # Safety
///
/// `object` is a live library.
pub(crate) unsafe fn copied(object: *mut ObjectHeader) -> *mut ObjectHeader {
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "the allocator returns memory aligned for every type"
    )]
    let made =
        crate::allocator::allocate(core::mem::size_of::<LibraryObject>()).cast::<LibraryObject>();
    // SAFETY: the caller's guarantee; the new object has room for a library.
    unsafe {
        made.write(LibraryObject {
            header: ObjectHeader::new(FOREIGN_LIBRARY_TYPE_ID),
            name: (*as_library(object)).name,
        });
    }
    made.cast()
}

/// Returns the `ValueError` CPython raises for a deep copy of a library whose functions were
/// read, and for any copy of a C function, which holds a pointer.
pub(crate) fn not_copied() -> *mut crate::ExceptionObject {
    raise(
        ExceptionKind::ValueError,
        "ctypes objects containing pointers cannot be pickled",
    )
}

/// Frees a library a copy made; the name is immortal.
///
/// # Safety
///
/// `object` is a library whose last reference was released.
pub(crate) unsafe fn destroy(object: *mut ObjectHeader) {
    crate::allocator::free(object.cast());
}

/// Returns `CDLL`, the type of a library.
pub(crate) fn library_type() -> &'static TypeObject {
    &super::values::CDLL
}

#[cfg(test)]
mod tests;
