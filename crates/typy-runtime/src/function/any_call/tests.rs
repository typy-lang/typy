//! Tests of a call of an `Any` value through the boxed entry of its function.

use super::super::{FunctionDescriptor, FunctionObject};
use crate::Raising;
use crate::dict::DictObject;
use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::string::from_str;
use crate::tuple::{Field, TupleType};

/// A boxed entry that gives the number of positional arguments, boxed.
unsafe extern "C" fn counted(
    _function: *mut ObjectHeader,
    arguments: *mut ListObject,
    _keywords: *mut DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the call passes a live list.
    let length = unsafe { (*arguments).length };
    // SAFETY: a small word is inline.
    Raising::ok(unsafe { crate::boxed::typy_rt_box_int(crate::word::small(length)) })
}

/// A boxed entry of a nested function, which gives the function object it captures first.
unsafe extern "C" fn first_capture(
    function: *mut ObjectHeader,
    _arguments: *mut ListObject,
    _keywords: *mut DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the entry captures one live object after the function object's prefix.
    unsafe {
        let slot = core::ptr::with_exposed_provenance::<u64>(
            function.expose_provenance() + super::super::PREFIX,
        );
        let captured =
            core::ptr::with_exposed_provenance_mut::<ObjectHeader>(usize::try_from(*slot).unwrap());
        crate::refcount::typy_rt_increment(captured);
        Raising::ok(captured)
    }
}

/// Returns a descriptor of `code` that captures as `captures` says, with no boxed entry.
fn descriptor(code: *const core::ffi::c_void, captures: *const TupleType) -> FunctionDescriptor {
    FunctionDescriptor {
        name: from_str("f"),
        qualified_name: from_str("f"),
        code,
        captures,
        identity: core::ptr::null(),
        boxed: core::ptr::null(),
    }
}

/// Returns an empty list of open items and an empty dict of `str` keys and open values.
fn nothing() -> (*mut ListObject, *mut DictObject) {
    let open = crate::word::small(usize::try_from(OPEN_ITEMS).unwrap());
    (
        crate::list::new_list(ItemType::of(OPEN_ITEMS, core::ptr::null()), 0),
        crate::dict::typy_rt_dict_new(open, 0, open, 0, crate::word::small(0)),
    )
}

#[test]
fn typ_25_a_function_value_runs_its_boxed_entry_and_another_value_is_not_callable() {
    let entry = descriptor(counted as *const core::ffi::c_void, core::ptr::null());
    let mut own = descriptor(core::ptr::null(), core::ptr::null());
    own.boxed = &raw const entry;
    let function = Box::leak(Box::new(FunctionObject {
        header: ObjectHeader::new(crate::header::FUNCTION_TYPE_ID),
        descriptor: &raw const own,
    }));
    let (arguments, keywords) = nothing();
    // SAFETY: each object is live, and each is released.
    unsafe {
        let result =
            super::typy_rt_any_call(core::ptr::from_mut(function).cast(), arguments, keywords);
        assert_eq!(
            crate::boxed::typy_rt_unbox_int(result.value),
            crate::word::small(0)
        );
        typy_rt_decrement(result.value);
        let number = crate::boxed::typy_rt_box_float(1.5);
        let refused = super::typy_rt_any_call(number, arguments, keywords);
        let text =
            crate::exception::classes::BASE_EXCEPTION.str.unwrap()(refused.exception.cast()).value;
        let shown: String = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        assert_eq!(shown, "'float' object is not callable");
        for object in [
            text.cast(),
            refused.exception.cast(),
            number,
            arguments.cast(),
            keywords.cast::<ObjectHeader>(),
        ] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_the_boxed_entry_of_a_nested_function_captures_its_function_object() {
    let fields = [Field::plain(crate::list::ItemKind::Object, 0)];
    let captures = TupleType {
        size: 8,
        length: 1,
        fields: fields.as_ptr(),
    };
    let entry = descriptor(
        first_capture as *const core::ffi::c_void,
        &raw const captures,
    );
    let mut own = descriptor(core::ptr::null(), core::ptr::null());
    own.boxed = &raw const entry;
    let function = Box::leak(Box::new(FunctionObject {
        header: ObjectHeader::new(crate::header::FUNCTION_TYPE_ID),
        descriptor: &raw const own,
    }));
    let callee = core::ptr::from_mut(function).cast::<ObjectHeader>();
    let (arguments, keywords) = nothing();
    // SAFETY: each object is live, and each is released.
    unsafe {
        let held = (*callee).reference_count;
        let result = super::typy_rt_any_call(callee, arguments, keywords);
        assert!(core::ptr::eq(result.value, callee));
        typy_rt_decrement(result.value);
        assert_eq!((*callee).reference_count, held);
        typy_rt_decrement(arguments.cast());
        typy_rt_decrement(keywords.cast());
    }
}

#[test]
fn typ_25_a_class_runs_its_boxed_constructor_and_one_without_it_is_not_callable() {
    let entry = descriptor(counted as *const core::ffi::c_void, core::ptr::null());
    let class = Box::leak(Box::new(crate::type_object::TypeObject {
        call: (&raw const entry).cast(),
        ..crate::type_object::TypeObject::new("Point", &raw const crate::type_object::OBJECT)
    }));
    let plain = Box::leak(Box::new(crate::type_object::TypeObject::new(
        "Plain",
        &raw const crate::type_object::OBJECT,
    )));
    let (arguments, keywords) = nothing();
    // SAFETY: each object is live, and each made here is released.
    unsafe {
        let made = super::typy_rt_any_call(core::ptr::from_mut(class).cast(), arguments, keywords);
        assert_eq!(
            crate::boxed::typy_rt_unbox_int(made.value),
            crate::word::small(0)
        );
        typy_rt_decrement(made.value);
        let refused =
            super::typy_rt_any_call(core::ptr::from_mut(plain).cast(), arguments, keywords);
        assert!(!refused.exception.is_null());
        typy_rt_decrement(refused.exception.cast());
        typy_rt_decrement(arguments.cast());
        typy_rt_decrement(keywords.cast());
    }
}

#[test]
fn typ_25_a_bound_method_runs_its_entry_with_its_instance_first() {
    let entry = descriptor(counted as *const core::ffi::c_void, core::ptr::null());
    let mut own = descriptor(core::ptr::null(), core::ptr::null());
    own.boxed = &raw const entry;
    let instance = crate::boxed::typy_rt_box_float(1.5);
    let (arguments, keywords) = nothing();
    // SAFETY: each object is live, and each made here is released.
    unsafe {
        let bound = crate::method::typy_rt_method_new(
            (&raw const own).expose_provenance() as u64,
            instance.expose_provenance() as u64,
        );
        let result = super::typy_rt_any_call(bound.cast(), arguments, keywords);
        // The entry counts the instance among the positional arguments.
        assert_eq!(
            crate::boxed::typy_rt_unbox_int(result.value),
            crate::word::small(1)
        );
        for object in [
            result.value,
            bound.cast(),
            instance,
            arguments.cast(),
            keywords.cast(),
        ] {
            typy_rt_decrement(object);
        }
    }
}
