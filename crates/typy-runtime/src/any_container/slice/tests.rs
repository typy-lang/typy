//! Tests of slices of the built-in sequences `Any` values hold, against CPython 3.15.

use crate::header::ObjectHeader;
use crate::list::ItemKind;
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// Returns `value` as a boxed `int`.
fn int(value: i64) -> *mut ObjectHeader {
    // SAFETY: the word is inline.
    unsafe { crate::boxed::typy_rt_box_int(inline(value).unwrap()) }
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

/// Returns what `container[lower:upper:step]` gave: `repr` of it, or the exception's text.
fn sliced(container: *mut ObjectHeader, bounds: [*mut ObjectHeader; 3]) -> String {
    // SAFETY: each object is live, and the result is released.
    unsafe {
        let [lower, upper, step] = bounds;
        let result = super::typy_rt_any_slice(container, lower, upper, step);
        if result.exception.is_null() {
            let shown = read(crate::type_object::typy_rt_object_repr(result.value).value);
            typy_rt_decrement(result.value);
            return shown;
        }
        let exception = result.exception;
        let shown =
            read(crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value);
        let kind = (*exception).class().name().to_owned();
        typy_rt_decrement(exception.cast());
        format!("{kind}: {shown}")
    }
}

#[test]
fn typ_25_each_sequence_is_sliced_as_its_type_slices_it() {
    let none = crate::boxed::typy_rt_box_none();
    let two = int(2);
    let (one, minus, truth, letter) = (
        int(1),
        int(-1),
        crate::boxed::typy_rt_box_bool(true),
        crate::string::from_str("a").cast(),
    );
    let list =
        crate::list::typy_rt_list_new(inline(ItemKind::Int as i64).unwrap(), inline(0).unwrap(), 0);
    let data = crate::bytes::from_slice(b"wxyz").cast::<ObjectHeader>();
    let text = crate::string::from_str("abcd").cast::<ObjectHeader>();
    // SAFETY: each object is live, and each is released.
    unsafe {
        for value in [1, 2, 3] {
            crate::list::typy_rt_list_append(list, inline(value).unwrap().cast_unsigned());
        }
        let array =
            crate::bytearray::typy_rt_bytearray_from_bytes(data.cast()).cast::<ObjectHeader>();
        let range = crate::range::object::typy_rt_range_new(
            inline(0).unwrap(),
            inline(5).unwrap(),
            inline(1).unwrap(),
        )
        .value
        .cast::<ObjectHeader>();
        let table = crate::dict::typy_rt_dict_new(
            inline(ItemKind::Int as i64).unwrap(),
            0,
            inline(ItemKind::Int as i64).unwrap(),
            0,
            inline(0).unwrap(),
        )
        .cast::<ObjectHeader>();
        let cases = [
            (list.cast(), [one, none, none], "[2, 3]"),
            (text, [none, none, minus], "'dcba'"),
            (data, [none, truth, none], "b'w'"),
            (array, [one, none, none], "bytearray(b'xyz')"),
            (range, [none, none, two], "range(0, 5, 2)"),
            (
                list.cast(),
                [letter, none, none],
                "TypeError: slice indices must be integers or have an __index__ method",
            ),
            (table, [one, none, none], "KeyError: slice(1, None, None)"),
            (
                one,
                [none, none, none],
                "TypeError: 'int' object is not subscriptable",
            ),
        ];
        for (container, bounds, expected) in cases {
            assert_eq!(sliced(container, bounds), expected);
        }
        for object in [
            two,
            none,
            one,
            minus,
            truth,
            letter,
            list.cast(),
            data,
            text,
            array,
            range,
            table,
        ] {
            typy_rt_decrement(object);
        }
    }
}
