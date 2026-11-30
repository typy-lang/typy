//! Tests of `range` as a value, against CPython's results.

use super::{
    RangeObject, typy_rt_range_bound, typy_rt_range_contains, typy_rt_range_count,
    typy_rt_range_equal, typy_rt_range_get, typy_rt_range_index, typy_rt_range_length,
    typy_rt_range_new, typy_rt_range_slice,
};
use crate::header::ObjectHeader;
use crate::int::value::Integer;
use crate::string::{StrObject, code_point, length};
use crate::word::{inline, inline_value};

fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns `range(start, stop, step)`.
fn range(start: i64, stop: i64, step: i64) -> *mut RangeObject {
    // SAFETY: the words are inline.
    let made = unsafe { typy_rt_range_new(word(start), word(stop), word(step)) };
    assert!(made.exception.is_null());
    made.value
}

fn release<T>(object: *mut T) {
    // SAFETY: the test holds a reference.
    unsafe { crate::refcount::typy_rt_decrement(object.cast()) };
}

fn text(value: *mut StrObject) -> String {
    // SAFETY: the string is live and owned here.
    unsafe {
        let shown = (0..length(value))
            .map(|index| char::from_u32(code_point(value, index)).unwrap())
            .collect();
        crate::refcount::typy_rt_decrement(value.cast());
        shown
    }
}

/// Returns `repr(range)`.
fn repr(range: *mut RangeObject) -> String {
    // SAFETY: the range is live.
    text(unsafe { super::range_repr(range.cast()) }.value)
}

/// Returns `len(range)`.
fn len(range: *mut RangeObject) -> i64 {
    // SAFETY: the range is live.
    inline_value(unsafe { typy_rt_range_length(range) }.value)
}

#[test]
fn a_range_has_cpython_s_length_items_and_text() {
    let cases: [(i64, i64, i64, i64, &str); 5] = [
        (0, 5, 1, 5, "range(0, 5)"),
        (0, 10, 3, 4, "range(0, 10, 3)"),
        (10, 0, -3, 4, "range(10, 0, -3)"),
        (5, 5, 1, 0, "range(5, 5)"),
        (0, 5, -1, 0, "range(0, 5, -1)"),
    ];
    for (start, stop, step, length, shown) in cases {
        let made = range(start, stop, step);
        assert_eq!(len(made), length, "{shown}");
        assert_eq!(repr(made), shown);
        release(made);
    }
}

#[test]
fn a_zero_step_raises_value_error() {
    // SAFETY: the words are inline.
    let made = unsafe { typy_rt_range_new(word(0), word(1), word(0)) };
    assert_eq!(
        // SAFETY: the exception is live.
        unsafe { (*made.exception).kind() },
        crate::ExceptionKind::ValueError
    );
    release(made.exception);
}

#[test]
fn indexing_counts_from_either_end_and_refuses_one_outside() {
    let made = range(10, 0, -3);
    for (index, value) in [(0, 10), (3, 1), (-1, 1), (-4, 10)] {
        // SAFETY: the range is live.
        let item = unsafe { typy_rt_range_get(made, word(index)) };
        assert_eq!(inline_value(item.value), value, "[{index}]");
    }
    for index in [4, -5] {
        // SAFETY: the range is live.
        let item = unsafe { typy_rt_range_get(made, word(index)) };
        assert_eq!(
            // SAFETY: the exception is live.
            unsafe { (*item.exception).kind() },
            crate::ExceptionKind::IndexError
        );
        release(item.exception);
    }
    release(made);
}

#[test]
fn a_slice_is_the_range_cpython_builds() {
    // The slice's start, stop, step and mask, and the range it gives.
    let cases: [(i64, i64, i64, i64, &str); 4] = [
        (1, 8, 3, 7, "range(1, 8, 3)"),
        (0, 0, -1, 4, "range(9, -1, -1)"),
        (1, 100, 0, 3, "range(1, 10)"),
        (0, 0, 2, 4, "range(0, 10, 2)"),
    ];
    let made = range(0, 10, 1);
    for (start, stop, step, mask, shown) in cases {
        // SAFETY: the range is live and the bounds are inline words.
        let sliced =
            unsafe { typy_rt_range_slice(made, word(start), word(stop), word(step), word(mask)) };
        assert_eq!(repr(sliced.value), shown);
        release(sliced.value);
    }
    release(made);
}

#[test]
fn membership_and_equality_follow_cpython() {
    let made = range(1, 10, 3);
    for (value, inside) in [(1, true), (7, true), (8, false), (10, false), (0, false)] {
        assert_eq!(
            // SAFETY: the range is live.
            unsafe { typy_rt_range_contains(made, word(value)) },
            inside,
            "{value}"
        );
    }
    let falling = range(9, 0, -4);
    for (value, inside) in [(9, true), (1, true), (5, true), (0, false), (10, false)] {
        assert_eq!(
            // SAFETY: the range is live.
            unsafe { typy_rt_range_contains(falling, word(value)) },
            inside,
            "{value}"
        );
    }
    let pairs = [
        ((0, 0, 1), (5, 5, 2), true),
        ((1, 2, 1), (1, 9, 10), true),
        ((0, 3, 1), (0, 3, 2), false),
        ((0, 3, 1), (0, 3, 1), true),
        ((0, 3, 1), (1, 4, 1), false),
    ];
    for ((a, b, c), (d, e, f), equal) in pairs {
        let (left, right) = (range(a, b, c), range(d, e, f));
        // SAFETY: both ranges are live.
        assert_eq!(unsafe { typy_rt_range_equal(left, right) }, equal);
        // SAFETY: the type of each object says it is a range.
        let same = unsafe { super::range_hash(left.cast()) == super::range_hash(right.cast()) };
        assert_eq!(same, equal);
        release(left);
        release(right);
    }
    release(falling);
    release(made);
}

#[test]
fn bounds_and_truth_come_from_the_range() {
    let made = range(2, 9, 3);
    // SAFETY: the range is live; inline words hold no reference.
    unsafe {
        let bounds = [0, 1, 2].map(|which| inline_value(typy_rt_range_bound(made, word(which))));
        assert_eq!(bounds, [2, 9, 3]);
        assert!(super::range_is_true(made.cast()));
    }
    let empty = range(0, 0, 1);
    // SAFETY: the type says it is a range.
    assert!(!unsafe { super::range_is_true(empty.cast::<ObjectHeader>()) });
    release(empty);
    release(made);
}

#[test]
fn a_range_past_sys_maxsize_has_no_length() {
    let huge = Integer::from_i128(1 << 70).into_word();
    // SAFETY: the words are live.
    let made = unsafe { typy_rt_range_new(word(0), huge, word(1)) }.value;
    // SAFETY: the range is live.
    let length = unsafe { typy_rt_range_length(made) };
    assert_eq!(
        // SAFETY: the exception is live.
        unsafe { (*length.exception).kind() },
        crate::ExceptionKind::OverflowError
    );
    release(length.exception);
    // SAFETY: the range is live and the word is inline-free.
    unsafe {
        assert!(typy_rt_range_contains(made, word(5)));
        let text = super::range_repr(made.cast());
        assert_eq!(
            super::tests::text(text.value),
            "range(0, 1180591620717411303424)"
        );
        crate::refcount::typy_rt_int_decrement(huge);
    }
    release(made);
}

#[test]
fn lib_40_index_and_count_find_a_value_the_range_gives() {
    let (rising, falling) = (range(2, 20, 3), range(10, 0, -2));
    // SAFETY: the ranges are live, and the words inline.
    unsafe {
        assert_eq!(inline_value(typy_rt_range_index(rising, word(8)).value), 2);
        assert_eq!(inline_value(typy_rt_range_index(falling, word(4)).value), 3);
        assert_eq!(inline_value(typy_rt_range_count(rising, word(8))), 1);
        assert_eq!(inline_value(typy_rt_range_count(rising, word(9))), 0);
        let missing = typy_rt_range_index(rising, word(9));
        assert_eq!(
            text(
                crate::exception::classes::BASE_EXCEPTION.str.unwrap()(missing.exception.cast())
                    .value
            ),
            "range.index(x): x not in range"
        );
        crate::refcount::typy_rt_decrement(missing.exception.cast());
    }
    release(rising);
    release(falling);
}

/// Returns `range(start, stop, step)` of bounds that may be large integers.
fn long_range(start: i128, stop: i128, step: i128) -> *mut RangeObject {
    let [start, stop, step] =
        [start, stop, step].map(|value| Integer::from_i128(value).into_word());
    // SAFETY: the words are live; the range takes its own references to them.
    let made = unsafe { typy_rt_range_new(start, stop, step) };
    for each in [start, stop, step] {
        // SAFETY: the words are owned here.
        unsafe { crate::refcount::typy_rt_int_decrement(each) };
    }
    assert!(made.exception.is_null());
    made.value
}

/// Returns the value of an `int` word that fits an `i128`, releasing the word.
fn value_of(word: i64) -> i128 {
    // SAFETY: the word is live and owned here.
    unsafe {
        let value = Integer::from_word(word).to_i128().unwrap();
        crate::refcount::typy_rt_int_decrement(word);
        value
    }
}

#[test]
fn a_length_past_two_to_the_62_up_to_sys_maxsize_is_given() {
    let mid = long_range(0, (1 << 62) + 5, 1);
    let largest = long_range(0, i128::from(i64::MAX), 1);
    // SAFETY: the ranges are live.
    unsafe {
        let length = typy_rt_range_length(mid);
        assert!(length.exception.is_null());
        assert_eq!(value_of(length.value), (1 << 62) + 5);
        let length = typy_rt_range_length(largest);
        assert!(length.exception.is_null());
        assert_eq!(value_of(length.value), i128::from(i64::MAX));
    }
    release(mid);
    release(largest);
}

#[test]
fn a_range_longer_than_sys_maxsize_is_sliced_by_large_integers() {
    let huge = long_range(0, 1 << 64, 1);
    let backwards = long_range(1 << 64, 0, -3);
    let slice = |range: *mut RangeObject, bounds: [i128; 3], present: i64| {
        let words = bounds.map(|value| Integer::from_i128(value).into_word());
        // SAFETY: the range and the words are live; the words are released once used.
        let made = unsafe {
            let made = typy_rt_range_slice(range, words[0], words[1], words[2], word(present));
            for each in words {
                crate::refcount::typy_rt_int_decrement(each);
            }
            made
        };
        assert!(made.exception.is_null());
        let shown = repr(made.value);
        release(made.value);
        shown
    };
    assert_eq!(slice(huge, [1, 3, 0], 3), "range(1, 3)");
    assert_eq!(
        slice(huge, [0, 0, 1 << 62], 4),
        "range(0, 18446744073709551616, 4611686018427387904)"
    );
    assert_eq!(
        slice(huge, [-2, 0, 0], 1),
        "range(18446744073709551614, 18446744073709551616)"
    );
    assert_eq!(slice(huge, [0, -(1 << 70), 0], 2), "range(0, 0)");
    assert_eq!(
        slice(huge, [1 << 70, 0, -1], 5),
        "range(18446744073709551615, -1, -1)"
    );
    assert_eq!(
        slice(backwards, [1, 4, 0], 3),
        "range(18446744073709551613, 18446744073709551604, -3)"
    );
    assert_eq!(
        slice(backwards, [-1, -(1 << 70), -1], 7),
        "range(1, 18446744073709551619, 3)"
    );
    // SAFETY: the range is live; a step of zero raises.
    unsafe {
        let made = typy_rt_range_slice(huge, word(0), word(0), word(0), word(4));
        assert_eq!((*made.exception).kind(), crate::ExceptionKind::ValueError);
        release(made.exception);
    }
    release(huge);
    release(backwards);
}

#[test]
fn a_reversed_range_steps_from_its_last_value_for_any_length() {
    let cases = [
        (
            long_range(0, 1 << 64, 1),
            "range(18446744073709551615, -1, -1)",
        ),
        (range(0, 10, 3), "range(9, -3, -3)"),
        (range(5, 0, -2), "range(1, 7, 2)"),
        (range(3, 3, 1), "range(2, 2, -1)"),
    ];
    for (source, expected) in cases {
        // SAFETY: the range is live.
        let backwards = unsafe { super::reversed(source) };
        assert_eq!(repr(backwards), expected);
        release(backwards);
        release(source);
    }
}

#[test]
fn a_float_is_in_a_range_as_the_whole_number_it_holds() {
    let evens = range(0, 10, 2);
    let huge = long_range(0, 1 << 71, 1 << 69);
    // SAFETY: the ranges are live.
    unsafe {
        for (value, expected) in [(4.0, true), (3.0, false), (4.5, false), (-2.0, false)] {
            assert_eq!(
                super::typy_rt_range_contains_float(evens, value),
                expected,
                "{value}"
            );
        }
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(!super::typy_rt_range_contains_float(evens, value));
        }
        // 2 ** 70, written as its bits, since Miri's `powi` is not exact.
        assert!(super::typy_rt_range_contains_float(
            huge,
            f64::from_bits(0x4450_0000_0000_0000)
        ));
        assert!(!super::typy_rt_range_contains_float(huge, 1e300));
    }
    release(evens);
    release(huge);
}
