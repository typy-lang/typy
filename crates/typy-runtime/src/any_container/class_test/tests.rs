//! Tests of `isinstance` and `issubclass` of classes held as `Any`, against CPython 3.15.

use crate::Raising;
use crate::header::ObjectHeader;
use crate::list::{ItemType, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::type_object::TypeObject;

/// Returns the type object `class` as an object.
fn class(class: &'static TypeObject) -> *mut ObjectHeader {
    core::ptr::from_ref(class).cast_mut().cast()
}

/// Returns a tuple of open items of `objects`.
fn tuple(objects: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let made = crate::list::new_list(open, objects.len());
    // SAFETY: the tuple has room for each object, which is live.
    unsafe {
        for object in objects {
            crate::list::push_retained(made, object.expose_provenance() as u64);
        }
        crate::list::typy_rt_tuple_seal(made);
    }
    made.cast()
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

/// Returns what a test gave: `True`, `False`, or the exception's text.
fn answer(result: Raising<*mut ObjectHeader>) -> String {
    // SAFETY: the result is live and owned here.
    unsafe {
        if result.exception.is_null() {
            return crate::boxed::typy_rt_unbox_bool(result.value).to_string();
        }
        let text = crate::exception::classes::BASE_EXCEPTION.str.unwrap()(result.exception.cast());
        let message = read(text.value);
        typy_rt_decrement(result.exception.cast());
        message
    }
}

#[test]
fn typ_25_isinstance_reads_a_class_or_a_tuple_of_classes() {
    use crate::type_object::{BOOL, FLOAT, INT, STR};
    let truth = crate::boxed::typy_rt_box_bool(true);
    let pair = tuple(&[class(&STR), class(&FLOAT)]);
    let nested = tuple(&[class(&STR), pair]);
    let cases = [
        (class(&INT), "true"),
        (class(&BOOL), "true"),
        (class(&STR), "false"),
        (pair, "false"),
        (nested, "false"),
        (tuple(&[class(&INT)]), "true"),
        (
            truth,
            "isinstance() arg 2 must be a type, a tuple of types, or a union",
        ),
    ];
    for (classes, expected) in cases {
        // SAFETY: both objects are live.
        let found = answer(unsafe { super::typy_rt_any_isinstance(truth, classes) });
        assert_eq!(found, expected);
    }
}

#[test]
fn typ_25_issubclass_needs_a_class_first() {
    use crate::exception::classes::{EXCEPTION, VALUE_ERROR};
    use crate::type_object::INT;
    let three = crate::boxed::typy_rt_box_bool(false);
    let cases = [
        (class(&VALUE_ERROR), class(&EXCEPTION), "true"),
        (class(&EXCEPTION), class(&VALUE_ERROR), "false"),
        (class(&INT), class(&EXCEPTION), "false"),
        (three, class(&INT), "issubclass() arg 1 must be a class"),
        (
            class(&INT),
            three,
            "issubclass() arg 2 must be a type, a tuple of types, or a union",
        ),
    ];
    for (tested, classes, expected) in cases {
        // SAFETY: both objects are live.
        let found = answer(unsafe { super::typy_rt_any_issubclass(tested, classes) });
        assert_eq!(found, expected);
    }
}

/// A generic class, and a copy of it for one set of types, whose `type()` is the generic one.
static GENERIC: TypeObject = TypeObject::new("Box", &raw const crate::type_object::OBJECT);
static COPY: TypeObject = TypeObject {
    public: &raw const GENERIC,
    ..TypeObject::new("Box[int]", &raw const crate::type_object::OBJECT)
};

#[test]
fn typ_25_a_copy_of_a_generic_class_is_a_subclass_of_the_generic_class() {
    use crate::type_object::INT;
    let cases = [
        (class(&COPY), class(&GENERIC), "true"),
        (class(&COPY), class(&INT), "false"),
        (class(&INT), class(&GENERIC), "false"),
    ];
    for (tested, classes, expected) in cases {
        // SAFETY: both objects are live.
        let found = answer(unsafe { super::typy_rt_any_issubclass(tested, classes) });
        assert_eq!(found, expected);
    }
}
