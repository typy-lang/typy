//! Tests of the binding of a call of an `Any` value, against CPython 3.15.

use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// The description of `def f(a, b=2, *rest, key=False, **extra)`.
const DESCRIPTION: &str = "f\n__main__.f\nN-a\nN=b\nA-rest\nK=key\nW-extra";

/// Returns `value` as a boxed `int`.
fn int(value: i64) -> *mut ObjectHeader {
    // SAFETY: the word is inline.
    unsafe { crate::boxed::typy_rt_box_int(inline(value).unwrap()) }
}

/// Returns a list of open items holding `objects`, whose references it takes over.
fn open(objects: &[*mut ObjectHeader]) -> *mut ListObject {
    let list = crate::list::new_list(ItemType::of(OPEN_ITEMS, core::ptr::null()), objects.len());
    for object in objects {
        // SAFETY: each object is live and owned here.
        unsafe {
            crate::list::push_retained(list, object.expose_provenance() as u64);
            typy_rt_decrement(*object);
        }
    }
    list
}

/// Returns a dict of `str` keys and open values holding `entries`, whose values it takes over.
fn keywords(entries: &[(&str, *mut ObjectHeader)]) -> *mut crate::dict::DictObject {
    let open = inline(i64::from(OPEN_ITEMS)).unwrap();
    let dict = crate::dict::typy_rt_dict_new(open, 0, open, 0, inline(0).unwrap());
    for (name, value) in entries {
        let key = crate::string::from_str(name);
        // SAFETY: the dict takes references of its own; these are released after.
        unsafe {
            crate::dict::typy_rt_dict_set(
                dict,
                key.expose_provenance() as u64,
                value.expose_provenance() as u64,
            );
            typy_rt_decrement(key.cast());
            typy_rt_decrement(*value);
        }
    }
    dict
}

/// Returns the text of a `str`, which it releases.
fn read(text: *mut crate::string::StrObject) -> String {
    // SAFETY: the string is live and owned here.
    unsafe {
        let found = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        found
    }
}

/// Returns `repr` of the slots the call binds, or the exception's text; releases the inputs.
fn bound(arguments: *mut ListObject, given: *mut crate::dict::DictObject) -> String {
    let description = crate::string::from_str(DESCRIPTION);
    let defaults = open(&[int(2), crate::boxed::typy_rt_box_bool(false)]);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let result = super::typy_rt_any_bind(description, arguments, given, defaults);
        let shown = if result.exception.is_null() {
            let text = read(crate::type_object::typy_rt_object_repr(result.value.cast()).value);
            typy_rt_decrement(result.value.cast());
            text
        } else {
            let exception = result.exception;
            let text = read(
                crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value,
            );
            typy_rt_decrement(exception.cast());
            text
        };
        for object in [
            description.cast::<ObjectHeader>(),
            arguments.cast(),
            given.cast(),
            defaults.cast(),
        ] {
            typy_rt_decrement(object);
        }
        shown
    }
}

#[test]
fn typ_25_arguments_bind_to_parameters_as_cpython_binds_them() {
    assert_eq!(
        bound(open(&[int(1)]), keywords(&[])),
        "[1, 2, (), False, {}]"
    );
    assert_eq!(
        bound(open(&[int(1), int(5), int(6), int(7)]), keywords(&[])),
        "[1, 5, (6, 7), False, {}]"
    );
    assert_eq!(
        bound(
            open(&[]),
            keywords(&[("b", int(3)), ("a", int(4)), ("z", int(9))])
        ),
        "[4, 3, (), False, {'z': 9}]"
    );
    assert_eq!(
        bound(
            open(&[int(1)]),
            keywords(&[("key", crate::boxed::typy_rt_box_bool(true))])
        ),
        "[1, 2, (), True, {}]"
    );
}

#[test]
fn typ_25_a_call_that_does_not_fit_raises_cpython_s_type_error() {
    assert_eq!(
        bound(open(&[]), keywords(&[])),
        "f() missing 1 required positional argument: 'a'"
    );
    assert_eq!(
        bound(open(&[int(1)]), keywords(&[("a", int(2))])),
        "f() got multiple values for argument 'a'"
    );
}
