//! The values of `ctypes` that are no `ctypes` object: `CDLL`, the class of a loaded library,
//! and `cdll`, the loader of libraries, each held as a value as CPython writes it (FFI-10).

use crate::Raising;
use crate::header::{IMMORTAL, LIBRARY_LOADER_TYPE_ID, ObjectHeader};
use crate::string::StrObject;
use crate::type_object::{OBJECT, TypeObject};

/// `ctypes.CDLL`, written `<class 'ctypes.CDLL'>`, the type of each library a declaration
/// loads (FFI-09).
#[unsafe(export_name = "typy_rt_ctypes_cdll")]
pub(crate) static CDLL: TypeObject = TypeObject {
    hash: Some(crate::instance::typy_rt_identity_hash),
    repr: Some(super::library::library_repr),
    module: "ctypes".as_ptr(),
    module_length: 6,
    ..TypeObject::new("CDLL", &raw const OBJECT)
};

/// The type of `ctypes.cdll`.
pub(crate) static LIBRARY_LOADER: TypeObject = TypeObject {
    hash: Some(crate::instance::typy_rt_identity_hash),
    repr: Some(loader_repr),
    module: "ctypes".as_ptr(),
    module_length: 6,
    ..TypeObject::new("LibraryLoader", &raw const OBJECT)
};

/// `ctypes.cdll`, the one loader.
#[unsafe(export_name = "typy_rt_ctypes_cdll_loader")]
pub(crate) static LOADER: ObjectHeader = ObjectHeader {
    reference_count: IMMORTAL,
    type_id: LIBRARY_LOADER_TYPE_ID,
};

/// Writes the loader as CPython's `object.__repr__` writes it.
unsafe extern "C" fn loader_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    Raising::ok(crate::instance::object_text(
        object,
        "ctypes",
        "LibraryLoader",
    ))
}

/// The code of a function of `ctypes` held as a value, which no call reaches: the compiler
/// reads a call through the value as the function's own.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_ctypes_value_called() {
    crate::libc::abort_with(b"typy runtime: a ctypes function was called through its object\n");
}
