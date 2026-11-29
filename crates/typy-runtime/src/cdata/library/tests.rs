//! Tests of library objects and C functions held as values: how they are written, named,
//! typed and copied.

use super::super::tests::{message, text};
use super::{LibraryObject, typy_rt_ctypes_library_name};
use crate::copy::{typy_rt_system_copy, typy_rt_system_deepcopy};
use crate::header::{FOREIGN_FUNCTION_TYPE_ID, FOREIGN_LIBRARY_TYPE_ID, IMMORTAL, ObjectHeader};
use crate::type_object::type_of;

/// Returns an immortal library of `name`, or of `CDLL(None)` for a null name.
fn library(name: *const crate::string::StrObject) -> LibraryObject {
    LibraryObject {
        header: ObjectHeader {
            reference_count: IMMORTAL,
            type_id: FOREIGN_LIBRARY_TYPE_ID,
        },
        name,
    }
}

/// Returns `repr` of `object` as its type writes it.
fn written(object: *mut ObjectHeader) -> String {
    // SAFETY: the object is live, and its type has a `repr`.
    unsafe {
        let repr = type_of(object).repr.expect("the type writes its objects");
        text(repr(object).value)
    }
}

/// Returns the hexadecimal digits that follow `marker` in `shown`, up to a space or `>`.
fn digits_after<'a>(shown: &'a str, marker: &str) -> &'a str {
    let start = shown.find(marker).map_or(0, |at| at + marker.len());
    let rest = &shown[start..];
    let end = rest.find([' ', '>']).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn a_library_is_written_with_its_name_and_its_address_as_its_handle() {
    let name = crate::string::from_parts(&["libm.so.6"]);
    let mut object = library(name);
    let pointer = (&raw mut object).cast::<ObjectHeader>();
    let shown = written(pointer);
    assert!(shown.starts_with("<CDLL 'libm.so.6', handle "), "{shown}");
    let handle = digits_after(&shown, "handle ");
    assert_eq!(handle, digits_after(&shown, " at 0x"), "{shown}");
    assert_eq!(handle, format!("{:x}", pointer.addr()));
    // SAFETY: the library is live.
    let read = unsafe { typy_rt_ctypes_library_name(pointer) };
    assert_eq!(read, name.cast_const());
    // SAFETY: the type of a library is `CDLL` of `ctypes`.
    unsafe {
        assert_eq!(type_of(pointer).name(), "CDLL");
        assert_eq!(type_of(pointer).module(), "ctypes");
        crate::refcount::typy_rt_decrement(name.cast());
    }
}

#[test]
fn the_library_of_none_is_written_with_none_and_has_no_name() {
    let mut object = library(core::ptr::null());
    let pointer = (&raw mut object).cast::<ObjectHeader>();
    assert!(written(pointer).starts_with("<CDLL 'None', handle "));
    // SAFETY: the library is live.
    assert!(unsafe { typy_rt_ctypes_library_name(pointer) }.is_null());
}

#[test]
fn a_copy_of_a_library_is_a_new_object_of_the_same_library_and_a_deep_copy_refuses() {
    let name = crate::string::from_parts(&["libc.so.6"]);
    let mut object = library(name);
    let pointer = (&raw mut object).cast::<ObjectHeader>();
    // SAFETY: the library is live; the copy is the test's own.
    unsafe {
        let copied = typy_rt_system_copy(pointer);
        assert!(copied.exception.is_null());
        let copy = copied.value;
        assert_ne!(copy, pointer);
        assert_eq!((*copy).reference_count, 1);
        assert_eq!(typy_rt_ctypes_library_name(copy), name.cast_const());
        assert_eq!(type_of(copy).name(), "CDLL");
        crate::refcount::typy_rt_decrement(copy);
        let deep = typy_rt_system_deepcopy(pointer, core::ptr::null_mut());
        assert_eq!(
            message(deep.exception),
            "ctypes objects containing pointers cannot be pickled"
        );
        crate::refcount::typy_rt_decrement(name.cast());
    }
}

#[test]
fn a_c_function_is_a_func_ptr_that_hashes_by_its_object_and_is_never_copied() {
    let mut header = ObjectHeader {
        reference_count: IMMORTAL,
        type_id: FOREIGN_FUNCTION_TYPE_ID,
    };
    let pointer = &raw mut header;
    let shown = written(pointer);
    assert_eq!(
        shown,
        format!("<_FuncPtr object at 0x{:x}>", pointer.addr())
    );
    // SAFETY: the object is live; its type is `_FuncPtr` of `ctypes`, and each copy raises.
    unsafe {
        let ty = type_of(pointer);
        assert_eq!((ty.name(), ty.module()), ("_FuncPtr", "ctypes"));
        let hash = ty.hash.expect("a C function hashes");
        assert_eq!(
            hash(pointer),
            crate::instance::typy_rt_identity_hash(pointer)
        );
        for copied in [
            typy_rt_system_copy(pointer),
            typy_rt_system_deepcopy(pointer, core::ptr::null_mut()),
        ] {
            assert_eq!(
                message(copied.exception),
                "ctypes objects containing pointers cannot be pickled"
            );
        }
    }
}
