//! Tests of the errors of operations on `Any` values, each worded as CPython 3.12 to 3.15
//! word it.

use crate::type_object::{BYTEARRAY, BYTES, FLOAT, INT, LIST, NONE_TYPE, STR, TUPLE, TypeObject};

/// Returns the text of `str` of an exception, and releases it.
fn shown(exception: *mut crate::ExceptionObject) -> String {
    // SAFETY: the exception is live and owned here.
    unsafe {
        let text = crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast());
        let shown = (0..crate::string::length(text.value))
            .map(|index| char::from_u32(crate::string::code_point(text.value, index)).unwrap())
            .collect();
        crate::refcount::typy_rt_decrement(text.value.cast());
        crate::refcount::typy_rt_decrement(exception.cast());
        shown
    }
}

/// Returns the message of `operator` between values of `left` and `right`.
fn operands(operator: &str, left: &TypeObject, right: &TypeObject) -> String {
    let symbol = crate::string::from_str(operator);
    // SAFETY: the string is live, and the type objects are the runtime's statics.
    let message = shown(unsafe { super::typy_rt_any_operands_error(symbol, left, right) });
    // SAFETY: the string is live and owned here.
    unsafe { crate::refcount::typy_rt_decrement(symbol.cast()) };
    message
}

#[test]
fn typ_25_an_attribute_no_type_has_raises_attribute_error() {
    let name = crate::string::from_str("upper");
    // SAFETY: the string is live, and the type objects are the runtime's statics.
    unsafe {
        assert_eq!(
            shown(super::typy_rt_any_attribute_error(&raw const INT, 3, name)),
            "'int' object has no attribute 'upper'"
        );
        assert_eq!(
            shown(super::typy_rt_any_attribute_error(
                &raw const NONE_TYPE,
                0,
                name
            )),
            "'NoneType' object has no attribute 'upper'"
        );
        let class = (&raw const INT).expose_provenance() as u64;
        assert_eq!(
            shown(super::typy_rt_any_attribute_error(
                &raw const crate::type_object::TYPE,
                class,
                name
            )),
            "type object 'int' has no attribute 'upper'"
        );
        crate::refcount::typy_rt_decrement(name.cast());
    }
}

#[test]
fn typ_25_assigning_an_attribute_no_type_has_raises_attribute_error() {
    let name = crate::string::from_str("x");
    // SAFETY: the string is live, and the type object is the runtime's static.
    unsafe {
        assert_eq!(
            shown(super::typy_rt_any_store_error(&raw const INT, name)),
            "'int' object has no attribute 'x' and no __dict__ for setting new attributes"
        );
        crate::refcount::typy_rt_decrement(name.cast());
    }
}

#[test]
fn typ_25_a_binary_operator_no_type_defines_raises_cpythons_type_error() {
    let cases: [(&str, &TypeObject, &TypeObject, &str); 10] = [
        (
            "+",
            &STR,
            &INT,
            "can only concatenate str (not \"int\") to str",
        ),
        (
            "+",
            &LIST,
            &INT,
            "can only concatenate list (not \"int\") to list",
        ),
        (
            "+",
            &TUPLE,
            &INT,
            "can only concatenate tuple (not \"int\") to tuple",
        ),
        ("+", &BYTES, &INT, "can't concat int to bytes"),
        ("+", &BYTEARRAY, &INT, "can't concat int to bytearray"),
        (
            "*",
            &STR,
            &STR,
            "can't multiply sequence by non-int of type 'str'",
        ),
        (
            "*",
            &FLOAT,
            &STR,
            "can't multiply sequence by non-int of type 'float'",
        ),
        (
            "+",
            &INT,
            &STR,
            "unsupported operand type(s) for +: 'int' and 'str'",
        ),
        (
            "-",
            &STR,
            &STR,
            "unsupported operand type(s) for -: 'str' and 'str'",
        ),
        (
            "*",
            &INT,
            &NONE_TYPE,
            "unsupported operand type(s) for *: 'int' and 'NoneType'",
        ),
    ];
    for (operator, left, right, message) in cases {
        assert_eq!(operands(operator, left, right), message, "{operator}");
    }
}

#[test]
fn typ_25_a_unary_operator_the_type_does_not_define_raises_type_error() {
    let minus = crate::string::from_str("-");
    // SAFETY: the string is live, and the type objects are the runtime's statics.
    unsafe {
        assert_eq!(
            shown(super::typy_rt_any_unary_error(minus, &raw const STR)),
            "bad operand type for unary -: 'str'"
        );
        crate::refcount::typy_rt_decrement(minus.cast());
    }
}

#[test]
fn typ_25_a_builtin_given_a_value_of_another_type_raises_cpython_s_type_error() {
    let cases: [(&str, &TypeObject, &str); 7] = [
        ("abs", &LIST, "bad operand type for abs(): 'list'"),
        (
            "int",
            &NONE_TYPE,
            "int() argument must be a string, a bytes-like object or a real number, not 'NoneType'",
        ),
        (
            "float",
            &LIST,
            "float() argument must be a string or a real number, not 'list'",
        ),
        ("round", &STR, "type str doesn't define __round__ method"),
        (
            "ord",
            &INT,
            "ord() expected string of length 1, but int found",
        ),
        (
            "divmod",
            &STR,
            "unsupported operand type(s) for divmod(): 'str' and 'int'",
        ),
        (
            "range",
            &FLOAT,
            "'float' object cannot be interpreted as an integer",
        ),
    ];
    for (name, first, expected) in cases {
        let text = crate::string::from_str(name);
        // SAFETY: the string is live, and the type objects are the runtime's statics.
        let message =
            shown(unsafe { super::typy_rt_any_builtin_error(text, first, &raw const INT) });
        // SAFETY: the string is live and owned here.
        unsafe { crate::refcount::typy_rt_decrement(text.cast()) };
        assert_eq!(message, expected, "{name}");
    }
}

#[test]
fn typ_25_an_index_of_another_type_names_its_container() {
    let cases: [(&str, &str); 4] = [
        (
            "list index",
            "list indices must be integers or slices, not str",
        ),
        (
            "tuple index",
            "tuple indices must be integers or slices, not str",
        ),
        ("str index", "string indices must be integers, not 'str'"),
        (
            "bytes index",
            "byte indices must be integers or slices, not str",
        ),
    ];
    for (name, expected) in cases {
        let text = crate::string::from_str(name);
        // SAFETY: the string is live, and the type objects are the runtime's statics.
        let message = shown(unsafe {
            super::typy_rt_any_builtin_error(text, &raw const STR, &raw const STR)
        });
        // SAFETY: the string is live and owned here.
        unsafe { crate::refcount::typy_rt_decrement(text.cast()) };
        assert_eq!(message, expected, "{name}");
    }
}
