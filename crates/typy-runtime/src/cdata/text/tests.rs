//! Tests of `c_char`, `c_wchar` and `c_wchar_p` values, arrays, fields and arguments.

use super::super::made::{PROGRAM_MODULE, array_class};
use super::super::tests::{CHAR, WIDE, WIDE_TEXT, bytes_of, drop_object, message, repr, text};
use super::super::typy_rt_cdata_new;
use super::*;
use crate::word::inline;

fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

fn bytes(data: &[u8]) -> *mut StrObject {
    crate::bytes::from_slice(data)
}

fn string(value: &str) -> *mut StrObject {
    crate::string::from_str(value)
}

fn release(object: *mut StrObject) {
    // SAFETY: the test owns the object.
    unsafe { crate::refcount::typy_rt_decrement(object.cast()) };
}

#[test]
fn a_c_char_holds_one_byte_given_as_bytes_or_an_int() {
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let letter = typy_rt_cdata_new(&raw const CHAR);
        let given = bytes(b"a");
        assert!(typy_rt_cdata_set_char_bytes(letter, given).is_null());
        release(given);
        assert_eq!(bytes_of(typy_rt_cdata_get_char(letter)), b"a");
        assert_eq!(repr(letter), "c_char(b'a')");
        assert!(typy_rt_cdata_set_char_int(letter, word(66)).is_null());
        assert_eq!(bytes_of(typy_rt_cdata_get_char(letter)), b"B");
        let long = bytes(b"ab");
        assert_eq!(
            message(typy_rt_cdata_set_char_bytes(letter, long)),
            "one character bytes, bytearray, or an integer in range(256) expected, not bytes \
             of length 2"
        );
        release(long);
        assert_eq!(
            message(typy_rt_cdata_set_char_int(letter, word(300))),
            "integer not in range(256)"
        );
        let huge = crate::int::value::Integer::from_i128(1 << 70).into_word();
        assert_eq!(
            message(typy_rt_cdata_set_char_int(letter, huge)),
            "integer not in range(256)"
        );
        crate::refcount::typy_rt_int_decrement(huge);
        drop_object(letter);
    }
}

#[test]
fn a_c_wchar_holds_one_character() {
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let wide = typy_rt_cdata_new(&raw const WIDE);
        let given = string("\u{e9}");
        assert!(typy_rt_cdata_set_wide_char(wide, given).is_null());
        release(given);
        assert_eq!(text(typy_rt_cdata_get_wide_char(wide)), "\u{e9}");
        assert_eq!(repr(wide), "c_wchar('\u{e9}')");
        let long = string("ab");
        assert_eq!(
            message(typy_rt_cdata_set_wide_char(wide, long)),
            "a unicode character expected, not a string of length 2"
        );
        release(long);
        drop_object(wide);
    }
}

#[test]
fn a_c_wchar_p_holds_a_str_or_none_in_a_buffer_it_keeps() {
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let pointer = typy_rt_cdata_new(&raw const WIDE_TEXT);
        assert!(typy_rt_cdata_get_wide_text(pointer).is_null());
        let given = string("hi\u{1f600}");
        typy_rt_cdata_set_wide_text(pointer, given);
        release(given);
        assert_eq!(text(typy_rt_cdata_get_wide_text(pointer)), "hi\u{1f600}");
        typy_rt_cdata_set_wide_text(pointer, core::ptr::null_mut());
        assert!(typy_rt_cdata_get_wide_text(pointer).is_null());
        drop_object(pointer);
        let ok = string("ok");
        let buffer = typy_rt_ctypes_wide_text(ok);
        release(ok);
        assert_eq!(crate::string::length(buffer), 12);
        assert_eq!(
            text(typy_rt_str_from_wide_string(
                crate::string::typy_rt_bytes_data(buffer)
            )),
            "ok"
        );
        release(buffer);
        assert!(typy_rt_str_from_wide_string(core::ptr::null()).is_null());
    }
}

#[test]
fn an_array_of_c_char_reads_and_writes_its_value_and_raw_bytes() {
    let class = array_class(&CHAR, word(4), PROGRAM_MODULE).unwrap();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(class);
        let raw = bytes(b"abcd");
        assert!(typy_rt_cdata_set_chars_raw(array, raw).is_null());
        release(raw);
        let short = bytes(b"x");
        assert!(typy_rt_cdata_set_chars_value(array, short).is_null());
        release(short);
        assert_eq!(bytes_of(typy_rt_cdata_chars_value(array)), b"x");
        assert_eq!(bytes_of(typy_rt_cdata_chars_raw(array)), b"x\0cd");
        let long = bytes(b"abcde");
        assert_eq!(
            message(typy_rt_cdata_set_chars_value(array, long)),
            "byte string too long"
        );
        assert_eq!(
            message(typy_rt_cdata_set_chars_field(array, long)),
            "bytes too long (5, maximum length 4)"
        );
        release(long);
        let fits = bytes(b"wxyz");
        assert!(typy_rt_cdata_set_chars_field(array, fits).is_null());
        release(fits);
        assert_eq!(bytes_of(typy_rt_cdata_chars_value(array)), b"wxyz");
        drop_object(array);
    }
}

#[test]
fn an_array_of_c_wchar_reads_and_writes_its_value() {
    let class = array_class(&WIDE, word(3), PROGRAM_MODULE).unwrap();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(class);
        let full = string("xyz");
        assert!(typy_rt_cdata_set_wide_chars_value(array, full).is_null());
        release(full);
        assert_eq!(text(typy_rt_cdata_wide_chars_value(array)), "xyz");
        let short = string("a");
        assert!(typy_rt_cdata_set_wide_chars_field(array, short).is_null());
        release(short);
        assert_eq!(text(typy_rt_cdata_wide_chars_value(array)), "a");
        let long = string("wxyz");
        assert_eq!(
            message(typy_rt_cdata_set_wide_chars_value(array, long)),
            "string too long"
        );
        assert_eq!(
            message(typy_rt_cdata_set_wide_chars_field(array, long)),
            "string too long (4, maximum length 3)"
        );
        release(long);
        drop_object(array);
    }
}

#[test]
fn a_character_argument_is_its_code_or_ctypes_argument_error() {
    let one = bytes(b"q");
    let two = bytes(b"qr");
    let letter = string("e");
    let letters = string("ef");
    // SAFETY: the objects are live until released here.
    unsafe {
        assert_eq!(typy_rt_ctypes_char_argument(one, word(1)).value, word(113));
        assert_eq!(
            message(typy_rt_ctypes_char_argument(two, word(2)).exception),
            "argument 2: TypeError: one character bytes, bytearray, or an integer in \
             range(256) expected, not bytes of length 2"
        );
        assert_eq!(
            typy_rt_ctypes_wide_char_argument(letter, word(1)).value,
            word(101)
        );
        assert_eq!(
            message(typy_rt_ctypes_wide_char_argument(letters, word(1)).exception),
            "argument 1: TypeError: a unicode character expected, not a string of length 2"
        );
    }
    assert_eq!(
        typy_rt_ctypes_char_int_argument(word(99), word(1)).value,
        word(99)
    );
    assert_eq!(
        message(typy_rt_ctypes_char_int_argument(word(-1), word(1)).exception),
        "argument 1: TypeError: integer not in range(256)"
    );
    for object in [one, two, letter, letters] {
        release(object);
    }
    assert_eq!(bytes_of(typy_rt_bytes_from_char(0x141)), b"A");
    assert_eq!(text(typy_rt_str_from_wide_char(0x1f600)), "\u{1f600}");
    assert_eq!(text(typy_rt_str_from_wide_char(0xd800)), "\u{fffd}");
}
