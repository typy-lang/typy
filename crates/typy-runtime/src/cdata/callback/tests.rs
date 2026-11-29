//! Tests of function pointer objects: how they pass, test true, are written, and refuse a
//! null address.

use super::super::tests::{drop_object, message, repr, truth};
use super::super::{CDataClass, FUNCTION, typy_rt_cdata_argument, typy_rt_cdata_new};
use super::{typy_rt_ctypes_callback, typy_rt_ctypes_function_address};

/// Returns a function pointer class, as the compiler emits one.
fn function_class() -> CDataClass {
    let mut class = super::super::tests::class("CFunctionType", FUNCTION, 0, 8);
    class.pointers = 1;
    class
}

extern "C" fn twice(value: i32) -> i32 {
    value * 2
}

#[test]
fn a_callback_holds_its_address_which_it_passes_and_a_call_goes_to() {
    let class = function_class();
    let address = (twice as extern "C" fn(i32) -> i32) as *mut u8;
    // SAFETY: the object is made, used and dropped here.
    unsafe {
        let callback = typy_rt_ctypes_callback(&raw const class, address);
        assert_eq!(typy_rt_cdata_argument(callback), address);
        assert!(truth(callback));
        let shown = repr(callback);
        assert!(shown.starts_with("<CFunctionType object at 0x"), "{shown}");
        let target = typy_rt_ctypes_function_address(callback);
        assert!(target.exception.is_null());
        assert_eq!(target.value, address.expose_provenance());
        drop_object(callback);
    }
}

#[test]
fn a_null_function_pointer_is_false_and_a_call_through_it_raises() {
    let class = function_class();
    // SAFETY: the object is made, used and dropped here.
    unsafe {
        let null = typy_rt_cdata_new(&raw const class);
        assert!(!truth(null));
        let target = typy_rt_ctypes_function_address(null);
        assert_eq!(message(target.exception), "NULL pointer access");
        drop_object(null);
    }
}
