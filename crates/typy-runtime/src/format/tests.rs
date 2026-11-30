//! Tests of `format`: every case of a table whose results CPython 3.12 to 3.15 agree on, and
//! the cases the table does not reach.

mod cases;

use super::{
    typy_rt_ascii, typy_rt_format_bool, typy_rt_format_float, typy_rt_format_int,
    typy_rt_format_other, typy_rt_format_str,
};
use crate::Raising;
use crate::string::{StrObject, code_point, from_str, length};

/// A value of the table.
#[derive(Clone, Copy, Debug)]
pub(super) enum Value {
    /// An `int`, in decimal.
    Int(&'static str),
    /// A `bool`.
    Bool(bool),
    /// A `float`, by its bits.
    Float(u64),
    /// A `str`.
    Str(&'static str),
}

/// Returns the text of a runtime string, and releases it.
pub(super) fn text(string: *mut StrObject) -> String {
    // SAFETY: the runtime returns a live string, and every index is in bounds.
    let text = (0..unsafe { length(string) })
        .map(|index| char::from_u32(unsafe { code_point(string, index) }).unwrap_or('?'))
        .collect();
    // SAFETY: the string is no longer used.
    unsafe { crate::refcount::typy_rt_decrement(string.cast()) };
    text
}

/// Returns `ok` and the text, or the exception's type and message, and releases them.
pub(super) fn outcome(result: Raising<*mut StrObject>) -> (String, String) {
    if result.exception.is_null() {
        return ("ok".to_owned(), text(result.value));
    }
    // SAFETY: the runtime returned a live exception, released here.
    unsafe {
        let kind = (*result.exception).class().name().to_owned();
        let message = (*result.exception).message;
        crate::refcount::typy_rt_increment(message.cast());
        crate::refcount::typy_rt_decrement(result.exception.cast());
        (kind, text(message))
    }
}

/// Returns `format(int(digits), spec)`.
fn format_int(digits: &str, spec: &str) -> (String, String) {
    let text = from_str(digits);
    // SAFETY: the text is live; the parsed word is released after it is formatted.
    let word = unsafe {
        let parsed = crate::int::typy_rt_int_from_str(text, 21);
        assert!(parsed.exception.is_null());
        crate::refcount::typy_rt_decrement(text.cast());
        parsed.value
    };
    format_word(word, spec)
}

/// Returns `format(value, spec)` of an `int` word, and releases the word.
fn format_word(word: i64, spec: &str) -> (String, String) {
    let spec = from_str(spec);
    // SAFETY: the word and the specification are live until they are released here.
    let result = unsafe {
        let result = typy_rt_format_int(word, spec);
        crate::refcount::typy_rt_int_decrement(word);
        crate::refcount::typy_rt_decrement(spec.cast());
        result
    };
    outcome(result)
}

/// Returns `format(value, spec)`.
fn format(value: Value, spec: &str) -> (String, String) {
    if let Value::Int(digits) = value {
        return format_int(digits, spec);
    }
    let spec = from_str(spec);
    // SAFETY: each string and word is live until it is released at the end.
    let result = unsafe {
        match value {
            Value::Int(_) => unreachable!("an `int` is formatted above"),
            Value::Bool(value) => typy_rt_format_bool(if value { 3 } else { 1 }, spec),
            Value::Float(bits) => typy_rt_format_float(f64::from_bits(bits), spec),
            Value::Str(value) => {
                let text = from_str(value);
                let result = typy_rt_format_str(text, spec);
                crate::refcount::typy_rt_decrement(text.cast());
                result
            }
        }
    };
    // SAFETY: the specification is no longer used.
    unsafe { crate::refcount::typy_rt_decrement(spec.cast()) };
    outcome(result)
}

#[test]
fn every_value_formats_as_cpython_formats_it() {
    let mut failures = Vec::new();
    // Miri interprets every step of the large-integer arithmetic, so it checks a sample that
    // still reaches every formatter; the native run checks every case.
    let step = if cfg!(miri) { 97 } else { 1 };
    for (value, spec, kind, expected) in cases::CASES.iter().step_by(step) {
        let actual = format(*value, spec);
        if actual != ((*kind).to_owned(), (*expected).to_owned()) {
            failures.push(format!(
                "{value:?} {spec:?}: {actual:?}, not ({kind:?}, {expected:?})"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {}:\n{}",
        failures.len(),
        cases::CASES.len(),
        failures.join("\n")
    );
}

#[test]
fn other_types_format_only_with_an_empty_specification() {
    let value = from_str("[1, 2]");
    let name = from_str("list");
    let empty = from_str("");
    let width = from_str("5");
    // SAFETY: each string is live until it is released at the end.
    unsafe {
        assert_eq!(
            outcome(typy_rt_format_other(value, empty, name)),
            ("ok".to_owned(), "[1, 2]".to_owned())
        );
        assert_eq!(
            outcome(typy_rt_format_other(value, width, name)),
            (
                "TypeError".to_owned(),
                "unsupported format string passed to list.__format__".to_owned()
            )
        );
        for string in [value, name, empty, width] {
            crate::refcount::typy_rt_decrement(string.cast());
        }
    }
}

#[test]
fn ascii_escapes_every_code_point_outside_ascii() {
    let text = from_str("'a\u{e9}\u{3b1}\u{1f600}'");
    // SAFETY: the string is live until it is released at the end.
    let escaped = unsafe { typy_rt_ascii(text) };
    assert_eq!(super::tests::text(escaped), "'a\\xe9\\u03b1\\U0001f600'");
    // SAFETY: the string is no longer used.
    unsafe { crate::refcount::typy_rt_decrement(text.cast()) };
}

#[test]
fn a_zero_fill_after_an_alignment_and_a_negative_zero_follow_cpython() {
    let cases = [
        (Value::Int("5"), "<05", "ok", "50000"),
        (Value::Int("5"), "^05", "ok", "00500"),
        (
            Value::Int("1180591620717411303424"),
            "c",
            "OverflowError",
            "Python int too large to convert to C long",
        ),
        (
            Value::Int("-5"),
            "c",
            "OverflowError",
            "%c arg not in range(0x110000)",
        ),
        (Value::Float((-0.0001_f64).to_bits()), "z.1f", "ok", "0.0"),
        (Value::Float((-0.0_f64).to_bits()), "z.0f", "ok", "0"),
    ];
    for (value, spec, kind, expected) in cases {
        assert_eq!(
            format(value, spec),
            (kind.to_owned(), expected.to_owned()),
            "{value:?} {spec:?}"
        );
    }
}

#[test]
fn the_character_of_an_int_takes_any_value_of_a_c_long() {
    let too_large = "Python int too large to convert to C long";
    let out_of_range = "%c arg not in range(0x110000)";
    for (digits, message) in [
        ("9223372036854775808", too_large),
        ("-9223372036854775809", too_large),
        ("9223372036854775807", out_of_range),
        ("-9223372036854775808", out_of_range),
        ("-1", out_of_range),
    ] {
        assert_eq!(
            format_int(digits, "c"),
            ("OverflowError".to_owned(), message.to_owned()),
            "{digits}"
        );
    }
}

#[test]
fn an_int_too_large_for_a_float_type_raises_overflow_error() {
    let huge = format!("1{}", "0".repeat(400));
    for spec in ["f", "e", "g", "%"] {
        assert_eq!(
            format_int(&huge, spec),
            (
                "OverflowError".to_owned(),
                "int too large to convert to float".to_owned()
            ),
            "{spec}"
        );
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "building a 4300-digit integer takes hours under Miri; the same code runs in the other tests"
)]
fn an_int_of_more_than_4300_digits_is_not_formatted_in_decimal() {
    let mut big = crate::int::value::Integer::from_i128(1);
    let ten = crate::int::value::Integer::from_i128(10);
    for _ in 0..4300 {
        big = big.multiply(&ten);
    }
    let (kind, message) = format_word(big.into_word(), ",");
    assert_eq!(kind, "ValueError");
    assert!(
        message.starts_with("Exceeds the limit (4300 digits) for integer string conversion"),
        "{message}"
    );
}

#[test]
fn typ_25_an_object_is_formatted_by_its_own_type() {
    let spec = |text: &str| from_str(text);
    // SAFETY: each object and string is live, and each is released.
    unsafe {
        let large = {
            let power =
                crate::int::typy_rt_int_power(crate::word::small(2), crate::word::small(70));
            let boxed = crate::boxed::typy_rt_box_int(power.value);
            crate::refcount::typy_rt_int_decrement(power.value);
            boxed
        };
        let cases = [
            (crate::boxed::typy_rt_box_bool(true), ">5", ("ok", "    1")),
            (
                crate::boxed::typy_rt_box_int(crate::word::small(7)),
                "03",
                ("ok", "007"),
            ),
            (large, ",", ("ok", "1,180,591,620,717,411,303,424")),
            (crate::boxed::typy_rt_box_float(2.5), ".2f", ("ok", "2.50")),
            (from_str("ab").cast(), "^6", ("ok", "  ab  ")),
            (crate::boxed::typy_rt_box_none(), "", ("ok", "None")),
            (
                crate::boxed::typy_rt_box_none(),
                ">5",
                (
                    "TypeError",
                    "unsupported format string passed to NoneType.__format__",
                ),
            ),
        ];
        for (object, written, (kind, expected)) in cases {
            let given = spec(written);
            let found = outcome(super::typy_rt_format_object(object, given));
            assert_eq!(
                (found.0.as_str(), found.1.as_str()),
                (kind, expected),
                "{written}"
            );
            crate::refcount::typy_rt_decrement(given.cast());
            crate::refcount::typy_rt_decrement(object);
        }
    }
}

#[test]
fn a_float_whose_shortest_digits_round_up_to_a_power_of_ten_keeps_its_own_exponent() {
    // 1e23 is 99999999999999991611392, whose shortest digits are those of 10 ** 23.
    let value = Value::Float(1e23_f64.to_bits());
    for spec in [".17g", ".16e"] {
        assert_eq!(
            format(value, spec),
            ("ok".to_owned(), "9.9999999999999992e+22".to_owned()),
            "{spec}"
        );
    }
}

/// Formats an instance as a `__format__` that returns the specification in angle brackets.
unsafe extern "C" fn bracketed(
    _: *mut crate::header::ObjectHeader,
    spec: *const StrObject,
) -> Raising<*mut StrObject> {
    // SAFETY: the runtime passes a live specification, and every index is in bounds.
    let written: String = (0..unsafe { length(spec) })
        .map(|index| char::from_u32(unsafe { code_point(spec, index) }).unwrap_or('?'))
        .collect();
    Raising::ok(from_str(&format!("<{written}>")))
}

/// Raises `ValueError`, as a `__str__` that raises does.
unsafe extern "C" fn failing_str(_: *mut crate::header::ObjectHeader) -> Raising<*mut StrObject> {
    Raising::error(
        core::ptr::null_mut(),
        crate::exception::raise(crate::exception::ExceptionKind::ValueError, "no text"),
    )
}

#[test]
fn cls_50_an_instance_formats_through_its_class_s_format_or_else_its_str() {
    use crate::type_object::{OBJECT, TypeObject};
    let layout: &'static crate::tuple::TupleType = Box::leak(Box::new(crate::tuple::TupleType {
        size: 0,
        length: 0,
        fields: core::ptr::null(),
    }));
    let mut formatted = TypeObject::new("Formatted", &raw const OBJECT);
    formatted.fields = layout;
    formatted.format = Some(bracketed);
    let mut silent = TypeObject::new("Silent", &raw const OBJECT);
    silent.fields = layout;
    silent.str = Some(failing_str);
    let classes: [&'static TypeObject; 2] =
        [formatted, silent].map(|class| &*Box::leak(Box::new(class)));
    let (spec, empty) = (from_str(">5"), from_str(""));
    let expected = [("ok", "<>5>"), ("ValueError", "no text")];
    for ((class, given), (kind, text)) in classes.into_iter().zip([spec, empty]).zip(expected) {
        // SAFETY: the class lays out no attributes; the instance is released.
        unsafe {
            let instance = crate::instance::typy_rt_instance_new(class).cast();
            assert_eq!(
                outcome(super::typy_rt_format_object(instance, given)),
                (kind.to_owned(), text.to_owned())
            );
            crate::refcount::typy_rt_decrement(instance);
        }
    }
    // SAFETY: the strings are owned here.
    unsafe {
        crate::refcount::typy_rt_decrement(spec.cast());
        crate::refcount::typy_rt_decrement(empty.cast());
    }
}
