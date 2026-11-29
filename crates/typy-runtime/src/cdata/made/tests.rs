//! Tests of the classes made while the program runs.

use super::super::tests::{DOUBLE, INT, class, message};
use super::super::{ARRAY, CDataClass, POINTER};
use super::{
    CTYPES_MODULE, PROGRAM_MODULE, array_class, typy_rt_cdata_array_class,
    typy_rt_cdata_class_size, typy_rt_cdata_pointer_class, typy_rt_cdata_register,
};
use crate::int::value::Integer;
use crate::word::inline;

#[test]
fn an_array_class_is_made_once_for_its_item_and_length() {
    let first = array_class(&INT, inline(3).unwrap(), PROGRAM_MODULE).unwrap();
    let again = array_class(&INT, inline(3).unwrap(), CTYPES_MODULE).unwrap();
    let other = array_class(&INT, inline(13).unwrap(), PROGRAM_MODULE).unwrap();
    assert!(core::ptr::eq(first, again));
    assert!(!core::ptr::eq(first, other));
    assert_eq!((first.kind, first.length, first.size), (ARRAY, 3, 12));
    assert_eq!(first.type_object.name(), "c_int_Array_3");
    assert_eq!(first.type_object.module(), "__main__");
    assert_eq!(first.name(), "c_int_Array_3");
    assert!(core::ptr::eq(first.item, &raw const INT));
    assert_eq!(other.type_object.name(), "c_int_Array_13");
    let empty = array_class(&DOUBLE, inline(0).unwrap(), CTYPES_MODULE).unwrap();
    assert_eq!((empty.size, empty.type_object.module()), (0, "ctypes"));
}

#[test]
fn a_length_out_of_range_raises_as_cpython_does() {
    let negative = array_class(&INT, inline(-2).unwrap(), PROGRAM_MODULE).unwrap_err();
    assert_eq!(message(negative), "Array length must be >= 0, not -2");
    let huge = Integer::from_i128(1 << 70).into_word();
    let refused = array_class(&INT, huge, PROGRAM_MODULE).unwrap_err();
    assert_eq!(
        message(refused),
        "cannot fit 'int' into an index-sized integer"
    );
    // SAFETY: the word is the test's own.
    unsafe { crate::refcount::typy_rt_int_decrement(huge) };
    let large = array_class(&DOUBLE, inline(1 << 60).unwrap(), PROGRAM_MODULE).unwrap_err();
    assert_eq!(message(large), "array too large");
}

#[test]
fn the_exported_functions_give_the_class_its_size_or_the_error() {
    // SAFETY: the classes are immortal.
    unsafe {
        let made = typy_rt_cdata_array_class(&raw const INT, inline(5).unwrap());
        assert!(made.exception.is_null());
        assert_eq!((*made.value).length, 5);
        assert_eq!(typy_rt_cdata_class_size(made.value), inline(20).unwrap());
        let refused = typy_rt_cdata_array_class(&raw const INT, inline(-1).unwrap());
        assert!(refused.value.is_null());
        assert_eq!(
            message(refused.exception),
            "Array length must be >= 0, not -1"
        );
    }
}

#[test]
fn a_pointer_class_is_made_once_for_its_item() {
    let array = array_class(&INT, inline(6).unwrap(), PROGRAM_MODULE).unwrap();
    // SAFETY: the classes are immortal.
    unsafe {
        let pointer = typy_rt_cdata_pointer_class(array);
        assert!(core::ptr::eq(pointer, typy_rt_cdata_pointer_class(array)));
        let pointer = &*pointer;
        assert_eq!(
            (pointer.kind, pointer.size, pointer.pointers),
            (POINTER, 8, 1)
        );
        assert_eq!(pointer.type_object.name(), "LP_c_int_Array_6");
        assert_eq!(pointer.type_object.module(), "ctypes");
        assert!(core::ptr::eq(pointer.item, array));
    }
}

#[test]
fn a_registered_class_is_the_one_a_request_gives() {
    static EMITTED: CDataClass = CDataClass {
        item: &raw const INT,
        length: 7,
        ..class("c_int_Array_7", ARRAY, 0, 28)
    };
    static POINTER_FIRST: CDataClass = CDataClass {
        item: &raw const INT,
        ..class("LP_c_int", POINTER, 0, 8)
    };
    static DOUBLES: CDataClass = CDataClass {
        item: &raw const DOUBLE,
        length: 7,
        ..class("c_double_Array_7", ARRAY, 0, 56)
    };
    let list = [
        &raw const POINTER_FIRST,
        &raw const DOUBLES,
        &raw const EMITTED,
        core::ptr::null(),
    ];
    // SAFETY: the list lives until it is replaced below.
    unsafe { typy_rt_cdata_register(list.as_ptr()) };
    let found = array_class(&INT, inline(7).unwrap(), PROGRAM_MODULE).unwrap();
    let other = array_class(&INT, inline(8).unwrap(), PROGRAM_MODULE).unwrap();
    // SAFETY: an empty registry is allowed.
    unsafe { typy_rt_cdata_register(core::ptr::null()) };
    assert!(core::ptr::eq(found, &raw const EMITTED));
    assert!(!core::ptr::eq(other, &raw const EMITTED));
}
