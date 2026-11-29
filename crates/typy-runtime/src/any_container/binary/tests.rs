//! Tests of the operators of the built-in containers `Any` values hold, against CPython 3.15.

use crate::Raising;
use crate::header::ObjectHeader;
use crate::list::{ItemKind, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// Returns the `int` word of `value`.
fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns `value` as a boxed `int`.
fn int(value: i64) -> *mut ObjectHeader {
    // SAFETY: the word is inline.
    unsafe { crate::boxed::typy_rt_box_int(word(value)) }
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

/// Returns a list, or with `sealed` a tuple, of `int` items, or of open items when `open`.
fn sequence(values: &[i64], sealed: bool, open: bool) -> *mut ObjectHeader {
    let kind = if open {
        i64::from(OPEN_ITEMS)
    } else {
        ItemKind::Int as i64
    };
    let list = crate::list::typy_rt_list_new(word(kind), word(0), 0);
    for value in values {
        // SAFETY: the list is live; an open list takes the boxed object, released after.
        unsafe {
            if open {
                let object = int(*value);
                crate::list::typy_rt_list_append(list, object.expose_provenance() as u64);
                typy_rt_decrement(object);
            } else {
                crate::list::typy_rt_list_append(list, word(*value).cast_unsigned());
            }
            if sealed {
                crate::list::typy_rt_tuple_seal(list);
            }
        }
    }
    list.cast()
}

/// Returns a set, or a dict mapping each value to itself, of `int` items.
fn table(values: &[i64], dict: bool) -> *mut ObjectHeader {
    let kind = word(ItemKind::Int as i64);
    if dict {
        let made = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
        for value in values {
            // SAFETY: the dict is live, and the items are inline `int` words.
            unsafe {
                crate::dict::typy_rt_dict_set(
                    made,
                    word(*value).cast_unsigned(),
                    word(*value).cast_unsigned(),
                );
            }
        }
        return made.cast();
    }
    let made = crate::set::typy_rt_set_new(kind, 0);
    for value in values {
        // SAFETY: the set is live, and the item is an inline `int`.
        unsafe { crate::set::typy_rt_set_add(made, word(*value).cast_unsigned()) };
    }
    made.cast()
}

/// Returns what `left symbol right` gave: `repr` of the result, or the exception's text.
fn performs(left: *mut ObjectHeader, symbol: &str, right: *mut ObjectHeader) -> String {
    let text = crate::string::from_str(symbol);
    // SAFETY: each object is live, and each result is released.
    unsafe {
        let result: Raising<*mut ObjectHeader> = super::typy_rt_any_binary(left, right, text);
        typy_rt_decrement(text.cast());
        if result.exception.is_null() {
            let shown = read(crate::type_object::typy_rt_object_repr(result.value).value);
            typy_rt_decrement(result.value);
            return shown;
        }
        let shown = read(
            crate::exception::classes::BASE_EXCEPTION.str.unwrap()(result.exception.cast()).value,
        );
        typy_rt_decrement(result.exception.cast());
        shown
    }
}

/// Releases each object.
fn release(objects: &[*mut ObjectHeader]) {
    for object in objects {
        // SAFETY: each object is live and owned here.
        unsafe { typy_rt_decrement(*object) };
    }
}

#[test]
fn typ_25_lists_and_tuples_join_and_repeat() {
    let (numbers, open, pair) = (
        sequence(&[1, 2], false, false),
        sequence(&[3], false, true),
        sequence(&[4], true, false),
    );
    let (two, truth, half) = (
        int(2),
        crate::boxed::typy_rt_box_bool(true),
        crate::boxed::typy_rt_box_float(0.5),
    );
    let cases = [
        (numbers, "+", numbers, "[1, 2, 1, 2]"),
        (numbers, "+", open, "[1, 2, 3]"),
        (pair, "+", pair, "(4, 4)"),
        (numbers, "*", two, "[1, 2, 1, 2]"),
        (two, "*", pair, "(4, 4)"),
        (pair, "*", truth, "(4,)"),
        (
            numbers,
            "+",
            two,
            "can only concatenate list (not \"int\") to list",
        ),
        (
            numbers,
            "*",
            half,
            "can't multiply sequence by non-int of type 'float'",
        ),
        (
            pair,
            "-",
            pair,
            "unsupported operand type(s) for -: 'tuple' and 'tuple'",
        ),
    ];
    for (left, symbol, right, expected) in cases {
        assert_eq!(performs(left, symbol, right), expected, "{symbol}");
    }
    // SAFETY: the integer is new, and the box takes its own reference.
    let huge = unsafe {
        let power = crate::int::typy_rt_int_power(word(10), word(30)).value;
        let boxed = crate::boxed::typy_rt_box_int(power);
        crate::refcount::typy_rt_int_decrement(power);
        boxed
    };
    assert_eq!(
        performs(numbers, "*", huge),
        "cannot fit 'int' into an index-sized integer"
    );
    assert_eq!(performs(numbers, "*=", two), "[1, 2, 1, 2]");
    assert_eq!(performs(numbers, "+=", pair), "[1, 2, 1, 2, 4]");
    assert_eq!(performs(numbers, "+=", two), "'int' object is not iterable");
    release(&[numbers, open, pair, two, truth, half, huge]);
}

#[test]
fn typ_25_a_sequence_with_a_number_that_is_no_int_raises_cpython_s_type_error() {
    let (numbers, pair, two) = (
        sequence(&[1, 2], false, false),
        sequence(&[4], true, false),
        int(2),
    );
    let half = crate::boxed::typy_rt_box_float(0.5);
    let cases = [
        (two, "*", numbers, "[1, 2, 1, 2]"),
        (
            half,
            "*",
            numbers,
            "can't multiply sequence by non-int of type 'float'",
        ),
        (
            half,
            "*",
            pair,
            "can't multiply sequence by non-int of type 'float'",
        ),
        (
            numbers,
            "**",
            two,
            "unsupported operand type(s) for ** or pow(): 'list' and 'int'",
        ),
    ];
    for (left, symbol, right, expected) in cases {
        assert_eq!(performs(left, symbol, right), expected, "{symbol}");
    }
    release(&[numbers, pair, two, half]);
}

#[test]
fn typ_25_sets_and_dicts_combine_as_their_methods_do() {
    let (left, right) = (table(&[1, 2], false), table(&[2, 3], false));
    let (first, second) = (table(&[1], true), table(&[2], true));
    let words = {
        let kind = word(ItemKind::Object as i64);
        let made = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
        let key = crate::string::from_str("a");
        // SAFETY: the dict is live, and takes its own references.
        unsafe {
            crate::dict::typy_rt_dict_set(
                made,
                key.expose_provenance() as u64,
                key.expose_provenance() as u64,
            );
            typy_rt_decrement(key.cast());
        }
        made.cast::<ObjectHeader>()
    };
    let cases = [
        (left, "|", right, "{1, 2, 3}"),
        (left, "&", right, "{2}"),
        (left, "-", right, "{1}"),
        (left, "^", right, "{1, 3}"),
        (first, "|", second, "{1: 1, 2: 2}"),
        (
            first,
            "|",
            words,
            "this dict holds items of one declared type, which takes no str through Any",
        ),
        (
            left,
            "|",
            first,
            "unsupported operand type(s) for |: 'set' and 'dict'",
        ),
    ];
    for (one, symbol, other, expected) in cases {
        assert_eq!(performs(one, symbol, other), expected, "{symbol}");
    }
    for (symbol, expected) in [
        ("|=", "{1, 2, 3}"),
        ("-=", "{1}"),
        ("^=", "{1, 2, 3}"),
        ("&=", "{2, 3}"),
    ] {
        assert_eq!(performs(left, symbol, right), expected, "{symbol}");
    }
    assert_eq!(performs(first, "|=", second), "{1: 1, 2: 2}");
    release(&[left, right, first, second, words]);
}

/// Returns the `int` a decimal text writes, boxed.
fn big(text: &str) -> *mut ObjectHeader {
    let written = crate::string::from_str(text);
    // SAFETY: the text is live, and the base an inline word.
    unsafe {
        let parsed = crate::int::typy_rt_int_from_str(written, word(10)).value;
        typy_rt_decrement(written.cast());
        let boxed = crate::boxed::typy_rt_box_int(parsed);
        crate::refcount::typy_rt_int_decrement(parsed);
        boxed
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C maths library's `pow`")]
fn typ_25_two_ints_raise_to_an_int_or_for_a_negative_exponent_a_float() {
    let (two, ten, minus_one, zero) = (int(2), int(10), int(-1), int(0));
    let truth = crate::boxed::typy_rt_box_bool(true);
    let (huge, far) = (big(&"9".repeat(400)), big(&format!("-{}", "9".repeat(30))));
    let half = crate::boxed::typy_rt_box_float(0.5);
    let cases = [
        (two, ten, "1024"),
        (truth, two, "1"),
        (two, minus_one, "0.5"),
        (two, far, "0.0"),
        (zero, minus_one, "zero to a negative power"),
        (huge, minus_one, "int too large to convert to float"),
        (
            two,
            half,
            "unsupported operand type(s) for ** or pow(): 'int' and 'float'",
        ),
    ];
    for (base, exponent, expected) in cases {
        assert_eq!(performs(base, "**", exponent), expected);
    }
    release(&[two, ten, minus_one, zero, huge, far, half]);
}
