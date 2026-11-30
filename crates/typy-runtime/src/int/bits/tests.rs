//! Tests of the bit methods of `int` and `float`, against CPython 3.12 to 3.15's results.

use super::{
    typy_rt_float_is_integer, typy_rt_float_ratio, typy_rt_int_bit_count, typy_rt_int_bit_length,
    typy_rt_int_from_bytes, typy_rt_int_to_bytes,
};
use crate::int::value::Integer;
use crate::word::{inline, inline_value};

fn word(value: i128) -> i64 {
    Integer::from_i128(value).into_word()
}

fn small(word: i64) -> i64 {
    inline_value(word)
}

/// Returns the bytes a `bytes` object holds.
fn bytes_of(object: *mut crate::string::StrObject) -> Vec<u8> {
    // SAFETY: the object is live bytes, one byte a code point.
    unsafe {
        let size = crate::string::length(object);
        core::slice::from_raw_parts(crate::string::latin1_data(object), size).to_vec()
    }
}

#[test]
fn bit_length_and_bit_count_read_the_magnitude() {
    // SAFETY: each word is a live `int` word.
    unsafe {
        assert_eq!(small(typy_rt_int_bit_length(word(255))), 8);
        assert_eq!(small(typy_rt_int_bit_length(word(-256))), 9);
        assert_eq!(small(typy_rt_int_bit_length(word(0))), 0);
        assert_eq!(small(typy_rt_int_bit_length(word(1 << 100))), 101);
        assert_eq!(small(typy_rt_int_bit_count(word(1 << 100))), 1);
        assert_eq!(small(typy_rt_int_bit_count(word(-7))), 3);
    }
}

#[test]
fn to_bytes_writes_two_s_complement_in_either_order() {
    let big = crate::string::from_str("big");
    let little = crate::string::from_str("little");
    // SAFETY: the words and strings are live.
    unsafe {
        let written = typy_rt_int_to_bytes(word(1000), word(2), big, false);
        assert!(written.exception.is_null());
        assert_eq!(bytes_of(written.value), b"\x03\xe8");
        let written = typy_rt_int_to_bytes(word(-1), word(2), little, true);
        assert_eq!(bytes_of(written.value), b"\xff\xff");
        let written = typy_rt_int_to_bytes(word(-128), word(1), big, true);
        assert_eq!(bytes_of(written.value), b"\x80");
        let written = typy_rt_int_to_bytes(word(0), word(0), big, false);
        assert_eq!(bytes_of(written.value), b"");
    }
}

#[test]
fn to_bytes_refuses_what_cpython_refuses() {
    let big = crate::string::from_str("big");
    let middle = crate::string::from_str("middle");
    // SAFETY: the words and strings are live.
    unsafe {
        for (value, length, byteorder, signed) in [
            (256, 1, big, false),
            (-1, 1, big, false),
            (128, 1, big, true),
            (-129, 1, big, true),
            (-300, 1, big, true),
            (1, -1, big, false),
            (1, 1, middle, false),
        ] {
            let written = typy_rt_int_to_bytes(word(value), word(length), byteorder, signed);
            assert!(!written.exception.is_null(), "{value} {length}");
        }
    }
}

#[test]
fn from_bytes_reads_two_s_complement_in_either_order() {
    let big = crate::string::from_str("big");
    let little = crate::string::from_str("little");
    // SAFETY: the bytes and strings are live.
    unsafe {
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b"\xfc\x00"), big, true);
        assert_eq!(small(read.value), -1024);
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b"\x00\x01"), little, false);
        assert_eq!(small(read.value), 256);
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b""), big, true);
        assert_eq!(small(read.value), 0);
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b"\x80"), big, true);
        assert_eq!(small(read.value), -128);
    }
}

#[test]
fn as_integer_ratio_gives_the_reduced_fraction() {
    let part = |value: f64, which: i64| typy_rt_float_ratio(value, inline(which).unwrap());
    assert_eq!(small(part(0.1, 0).value), 3_602_879_701_896_397);
    assert_eq!(small(part(0.1, 1).value), 36_028_797_018_963_968);
    assert_eq!(small(part(-2.5, 0).value), -5);
    assert_eq!(small(part(-2.5, 1).value), 2);
    assert_eq!(small(part(1e300, 1).value), 1);
    assert_eq!(small(part(5e-324, 0).value), 1);
    assert_eq!(small(part(0.0, 1).value), 1);
    assert!(!part(f64::NAN, 0).exception.is_null());
    assert!(!part(f64::INFINITY, 0).exception.is_null());
}

#[test]
fn is_integer_holds_for_finite_whole_values() {
    assert!(typy_rt_float_is_integer(2.0));
    assert!(typy_rt_float_is_integer(-0.0));
    assert!(!typy_rt_float_is_integer(2.5));
    assert!(!typy_rt_float_is_integer(f64::INFINITY));
    assert!(!typy_rt_float_is_integer(f64::NAN));
}

#[test]
fn to_bytes_fits_a_negative_value_of_several_limbs_exactly() {
    let big = crate::string::from_str("big");
    // SAFETY: the words and strings are live.
    unsafe {
        let written = typy_rt_int_to_bytes(word(-(1 << 71)), word(9), big, true);
        assert_eq!(bytes_of(written.value), b"\x80\0\0\0\0\0\0\0\0");
        let written = typy_rt_int_to_bytes(word(-(1 << 64)), word(9), big, true);
        assert_eq!(bytes_of(written.value), b"\xff\0\0\0\0\0\0\0\0");
        let written = typy_rt_int_to_bytes(word(0), word(0), big, true);
        assert_eq!(bytes_of(written.value), b"");
        for (value, length) in [(-(1 << 71) - 1, 9), (1, 0), (1, 1 << 63), (1, 1 << 70)] {
            let written = typy_rt_int_to_bytes(word(value), word(length), big, true);
            assert!(!written.exception.is_null(), "{value} {length}");
        }
    }
}

#[test]
fn from_bytes_refuses_another_byteorder_and_stops_carrying_early() {
    let big = crate::string::from_str("big");
    let middle = crate::string::from_str("middle");
    // SAFETY: the bytes and strings are live.
    unsafe {
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b"\xff\xfe\xff"), big, true);
        assert_eq!(small(read.value), -257);
        let read = typy_rt_int_from_bytes(crate::bytes::from_slice(b"\x01"), middle, false);
        assert!(!read.exception.is_null());
    }
}
