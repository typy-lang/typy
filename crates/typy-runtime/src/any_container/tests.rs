//! Tests of the built-in collections an `Any` value holds, read and written by their item
//! kinds, with CPython's errors (TYP-25, ADR-0126).

use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{BYTES_TYPE_ID, ObjectHeader};
use crate::list::{ItemKind, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::word::{inline, inline_value};

/// Returns the `int` word of `value`.
fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns `value` as a boxed `int` object.
fn int(value: i64) -> *mut ObjectHeader {
    // SAFETY: the word is inline.
    unsafe { crate::boxed::typy_rt_box_int(word(value)) }
}

/// Returns a `str` object of `text`.
fn text(text: &str) -> *mut ObjectHeader {
    crate::string::from_str(text).cast()
}

/// Returns a `bytes` object of `text`, which is ASCII.
fn bytes(text: &str) -> *mut ObjectHeader {
    let object = crate::string::from_str(text);
    // SAFETY: the string was just made, one byte per code point.
    unsafe { (*object).header.type_id = BYTES_TYPE_ID };
    object.cast()
}

/// Returns a list of `int` items, or a tuple of them when `sealed`.
fn int_list(values: &[i64], sealed: bool) -> *mut ObjectHeader {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    for value in values {
        // SAFETY: the list is live, and the item is an inline `int`.
        unsafe { crate::list::typy_rt_list_append(list, word(*value).cast_unsigned()) };
    }
    if sealed {
        // SAFETY: the list was just made.
        unsafe { crate::list::typy_rt_tuple_seal(list) };
    }
    list.cast()
}

/// Returns a dict of `int` keys and values, or of open keys and values when `open`.
fn dict(entries: &[(i64, i64)], open: bool) -> *mut crate::dict::DictObject {
    let kind = if open {
        word(i64::from(OPEN_ITEMS))
    } else {
        word(ItemKind::Int as i64)
    };
    let made = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
    for (key, value) in entries {
        // SAFETY: the dict is live; an open dict takes the boxed objects, released after.
        unsafe {
            if open {
                let (key, value) = (int(*key), int(*value));
                crate::dict::typy_rt_dict_set(
                    made,
                    key.expose_provenance() as u64,
                    value.expose_provenance() as u64,
                );
                typy_rt_decrement(key);
                typy_rt_decrement(value);
            } else {
                crate::dict::typy_rt_dict_set(
                    made,
                    word(*key).cast_unsigned(),
                    word(*value).cast_unsigned(),
                );
            }
        }
    }
    made
}

/// Returns the exception's text, after checking it is of `kind`, and releases it.
fn raised(exception: *mut ExceptionObject, kind: ExceptionKind) -> String {
    assert!(!exception.is_null(), "nothing raised");
    // SAFETY: the exception is live and owned here.
    unsafe {
        assert!(crate::exception::classes::derives_from(
            (*exception).class(),
            kind.class()
        ));
        let shown = crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast());
        let text = (0..crate::string::length(shown.value))
            .map(|index| char::from_u32(crate::string::code_point(shown.value, index)).unwrap())
            .collect();
        typy_rt_decrement(shown.value.cast());
        typy_rt_decrement(exception.cast());
        text
    }
}

/// Returns the `int` a boxed object holds, and releases it.
fn number(object: *mut ObjectHeader) -> i64 {
    // SAFETY: the object is a live boxed `int`, owned here.
    unsafe {
        let value = inline_value(crate::boxed::typy_rt_unbox_int(object));
        typy_rt_decrement(object);
        value
    }
}

#[test]
fn typ_25_an_item_of_a_list_or_a_tuple_is_read_by_its_position() {
    let items = int_list(&[1, 2, 3], false);
    let pair = int_list(&[4, 5], true);
    let (first, last, outside, named) = (int(0), int(-1), int(7), text("a"));
    // SAFETY: each object is live, and each result is released.
    unsafe {
        assert_eq!(number(super::typy_rt_any_get_item(items, first).value), 1);
        assert_eq!(number(super::typy_rt_any_get_item(pair, last).value), 5);
        let missing = super::typy_rt_any_get_item(items, outside);
        assert_eq!(
            raised(missing.exception, ExceptionKind::IndexError),
            "list index out of range"
        );
        let wrong = super::typy_rt_any_get_item(pair, named);
        assert_eq!(
            raised(wrong.exception, ExceptionKind::TypeError),
            "tuple indices must be integers or slices, not str"
        );
        for object in [items, pair, first, last, outside, named] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_value_of_a_dict_is_read_by_its_key() {
    let typed = dict(&[(1, 10)], false);
    let open = dict(&[(2, 20)], true);
    let (one, two, named) = (int(1), int(2), text("k"));
    // SAFETY: each object is live, and each result is released.
    unsafe {
        assert_eq!(
            number(super::typy_rt_any_get_item(typed.cast(), one).value),
            10
        );
        assert_eq!(
            number(super::typy_rt_any_get_item(open.cast(), two).value),
            20
        );
        let missing = super::typy_rt_any_get_item(typed.cast(), two);
        assert_eq!(raised(missing.exception, ExceptionKind::KeyError), "2");
        let untaken = super::typy_rt_any_get_item(typed.cast(), named);
        assert_eq!(raised(untaken.exception, ExceptionKind::KeyError), "'k'");
        for object in [typed.cast(), open.cast(), one, two, named] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_character_a_byte_or_a_number_is_read_by_its_position() {
    let (word_text, data, first, named) = (text("ab"), bytes("xy"), int(0), text("i"));
    // SAFETY: the words are inline, and the range takes its own references.
    let range = unsafe { crate::range::object::typy_rt_range_new(word(5), word(9), word(1)) };
    // SAFETY: each object is live, and each result is released.
    unsafe {
        let character = super::typy_rt_any_get_item(word_text, first).value;
        assert_eq!(
            crate::string::code_point(character.cast(), 0),
            u32::from('a')
        );
        typy_rt_decrement(character);
        assert_eq!(number(super::typy_rt_any_get_item(data, first).value), 120);
        assert_eq!(
            number(super::typy_rt_any_get_item(range.value.cast(), first).value),
            5
        );
        let wrong = super::typy_rt_any_get_item(word_text, named);
        assert_eq!(
            raised(wrong.exception, ExceptionKind::TypeError),
            "string indices must be integers, not 'str'"
        );
        let past = int(9);
        let outside = super::typy_rt_any_get_item(data, past);
        assert!(!outside.exception.is_null());
        typy_rt_decrement(outside.exception.cast());
        let wrong = super::typy_rt_any_get_item(range.value.cast(), named);
        assert_eq!(
            raised(wrong.exception, ExceptionKind::TypeError),
            "range indices must be integers or slices, not str"
        );
        let unsubscriptable = super::typy_rt_any_get_item(first, first);
        assert_eq!(
            raised(unsubscriptable.exception, ExceptionKind::TypeError),
            "'int' object is not subscriptable"
        );
        for object in [word_text, data, first, named, past, range.value.cast()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_write_takes_a_value_its_item_kind_holds() {
    let list = int_list(&[1], false);
    let open = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
    let (first, seven, named) = (int(0), int(7), text("x"));
    // SAFETY: each object is live, and each result is released.
    unsafe {
        crate::list::typy_rt_list_append(open, seven.expose_provenance() as u64);
        assert!(
            super::typy_rt_any_set_item(list, first, seven)
                .exception
                .is_null()
        );
        assert_eq!(number(super::typy_rt_any_get_item(list, first).value), 7);
        let refused = super::typy_rt_any_set_item(list, first, named);
        assert_eq!(
            raised(refused.exception, ExceptionKind::TypeError),
            "this list holds items of one declared type, which takes no str through Any"
        );
        assert!(
            super::typy_rt_any_set_item(open.cast(), first, named)
                .exception
                .is_null()
        );
        let wrong = super::typy_rt_any_set_item(list, named, seven);
        assert!(!wrong.exception.is_null());
        typy_rt_decrement(wrong.exception.cast());
        let outside = super::typy_rt_any_set_item(list, seven, seven);
        assert!(!outside.exception.is_null());
        typy_rt_decrement(outside.exception.cast());
        let typed = dict(&[], false);
        assert!(
            super::typy_rt_any_set_item(typed.cast(), seven, seven)
                .exception
                .is_null()
        );
        assert_eq!(
            number(super::typy_rt_any_get_item(typed.cast(), seven).value),
            7
        );
        let key = super::typy_rt_any_set_item(typed.cast(), named, seven);
        assert!(!key.exception.is_null());
        typy_rt_decrement(key.exception.cast());
        let value = super::typy_rt_any_set_item(typed.cast(), seven, named);
        assert!(!value.exception.is_null());
        typy_rt_decrement(value.exception.cast());
        let constant = super::typy_rt_any_set_item(named, first, seven);
        assert_eq!(
            raised(constant.exception, ExceptionKind::TypeError),
            "'str' object does not support item assignment"
        );
        for object in [list, open.cast(), typed.cast(), first, seven, named] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_the_length_of_each_built_in_collection_is_its_number_of_items() {
    let list = int_list(&[1, 2, 3], false);
    let typed = dict(&[(1, 1), (2, 2)], false);
    let set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::set::typy_rt_set_add(set, word(4).cast_unsigned());
        let view = crate::dict::typy_rt_dict_view(typed, word(0));
        let range = crate::range::object::typy_rt_range_new(word(0), word(10), word(2)).value;
        let (name, data, five) = (text("abcd"), bytes("xy"), int(5));
        let length =
            |object: *mut ObjectHeader| inline_value(super::typy_rt_any_length(object).value);
        assert_eq!(length(list), 3);
        assert_eq!(length(typed.cast()), 2);
        assert_eq!(length(set.cast()), 1);
        assert_eq!(length(view.cast()), 2);
        assert_eq!(length(range.cast()), 5);
        assert_eq!(length(name), 4);
        assert_eq!(length(data), 2);
        let none = super::typy_rt_any_length(five);
        assert_eq!(
            raised(none.exception, ExceptionKind::TypeError),
            "object of type 'int' has no len()"
        );
        for object in [
            list,
            typed.cast(),
            set.cast(),
            view.cast(),
            range.cast(),
            name,
            data,
            five,
        ] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_in_looks_for_the_value_as_each_collection_holds_it() {
    let list = int_list(&[1, 2], false);
    let typed = dict(&[(1, 10)], false);
    let set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    let (one, three, named, half) = (
        int(1),
        int(3),
        text("b"),
        crate::boxed::typy_rt_box_float(1.0),
    );
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::set::typy_rt_set_add(set, word(1).cast_unsigned());
        let range = crate::range::object::typy_rt_range_new(word(0), word(3), word(1)).value;
        let (haystack, data, part) = (text("abc"), bytes("ab"), bytes("a"));
        let contains = |container: *mut ObjectHeader, value: *mut ObjectHeader| {
            super::typy_rt_any_contains(container, value).value
        };
        assert!(contains(list, one) && !contains(list, three) && contains(list, half));
        assert!(contains(typed.cast(), one) && !contains(typed.cast(), named));
        assert!(contains(set.cast(), one) && !contains(set.cast(), named));
        assert!(contains(range.cast(), one) && contains(range.cast(), half));
        assert!(!contains(range.cast(), three) && !contains(range.cast(), named));
        assert!(contains(haystack, named) && contains(data, part));
        assert!(!contains(data, three));
        let not_text = super::typy_rt_any_contains(haystack, one);
        assert_eq!(
            raised(not_text.exception, ExceptionKind::TypeError),
            "'in <string>' requires string as left operand, not int"
        );
        let not_bytes = super::typy_rt_any_contains(data, named);
        assert_eq!(
            raised(not_bytes.exception, ExceptionKind::TypeError),
            "a bytes-like object is required, not 'str'"
        );
        let no_container = super::typy_rt_any_contains(one, one);
        assert_eq!(
            raised(no_container.exception, ExceptionKind::TypeError),
            "argument of type 'int' is not a container or iterable"
        );
        for object in [
            list,
            typed.cast(),
            set.cast(),
            range.cast(),
            haystack,
            data,
            part,
        ] {
            typy_rt_decrement(object);
        }
        for object in [one, three, named, half] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_view_holds_a_key_a_value_or_a_pair() {
    let typed = dict(&[(1, 10)], false);
    let (one, ten, three) = (int(1), int(10), int(3));
    // SAFETY: each object is live, and each is released.
    unsafe {
        let keys = crate::dict::typy_rt_dict_view(typed, word(0));
        let values = crate::dict::typy_rt_dict_view(typed, word(1));
        let items = crate::dict::typy_rt_dict_view(typed, word(2));
        let pair = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
        crate::list::typy_rt_list_append(pair, one.expose_provenance() as u64);
        crate::list::typy_rt_list_append(pair, ten.expose_provenance() as u64);
        crate::list::typy_rt_tuple_seal(pair);
        let contains = |view: *mut crate::dict::view::ViewObject, value: *mut ObjectHeader| {
            super::typy_rt_any_contains(view.cast(), value).value
        };
        assert!(contains(keys, one) && !contains(keys, three));
        assert!(contains(values, ten) && !contains(values, one));
        assert!(contains(items, pair.cast()) && !contains(items, one));
        let short = int_list(&[1], true);
        assert!(!contains(items, short));
        for object in [
            keys.cast(),
            values.cast(),
            items.cast(),
            pair.cast(),
            short,
            typed.cast(),
        ] {
            typy_rt_decrement(object);
        }
        for object in [one, ten, three] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_view_holds_no_value_its_dict_cannot_hold_and_passes_over_a_removed_entry() {
    let typed = dict(&[(1, 10), (2, 20)], false);
    let (named, ten, twenty) = (text("a"), int(10), int(20));
    // SAFETY: each object is live, and each is released.
    unsafe {
        let keys = crate::dict::typy_rt_dict_view(typed, word(0));
        let values = crate::dict::typy_rt_dict_view(typed, word(1));
        let contains = |view: *mut crate::dict::view::ViewObject, value: *mut ObjectHeader| {
            let found = super::typy_rt_any_contains(view.cast(), value);
            assert!(found.exception.is_null());
            found.value
        };
        // A `str` is no key of a dict of `int` keys, as `'a' in {1: 10}.keys()` is false.
        assert!(!contains(keys, named));
        let removed = crate::dict::typy_rt_dict_pop(typed, word(1).cast_unsigned());
        assert_eq!(inline_value(removed.value.cast_signed()), 10);
        assert!(!contains(values, ten));
        assert!(contains(values, twenty));
        for object in [keys.cast(), values.cast(), typed.cast()] {
            typy_rt_decrement(object);
        }
        for object in [named, ten, twenty] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_dicts_and_sets_of_two_item_types_compare_entry_by_entry() {
    let typed = dict(&[(1, 10)], false);
    let open = dict(&[(1, 10)], true);
    let other = dict(&[(1, 11)], true);
    let typed_set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    let open_set = crate::set::typy_rt_set_new(word(i64::from(OPEN_ITEMS)), 0);
    let one = int(1);
    // SAFETY: each object is live, and each is released.
    unsafe {
        assert!(crate::dict::typy_rt_dict_equal(typed, open));
        assert!(crate::dict::typy_rt_dict_equal(open, typed));
        assert!(!crate::dict::typy_rt_dict_equal(typed, other));
        crate::set::typy_rt_set_add(typed_set, word(1).cast_unsigned());
        crate::set::typy_rt_set_add(open_set, one.expose_provenance() as u64);
        let equal = word(0);
        assert!(crate::set::typy_rt_set_compare(typed_set, open_set, equal));
        assert!(crate::set::typy_rt_set_compare(open_set, typed_set, equal));
        let text_set = crate::set::typy_rt_set_new(word(ItemKind::Object as i64), 0);
        let named = text("x");
        crate::set::typy_rt_set_add(text_set, named.expose_provenance() as u64);
        assert!(!crate::set::typy_rt_set_compare(typed_set, text_set, equal));
        for object in [
            typed.cast(),
            open.cast(),
            other.cast(),
            typed_set.cast(),
            open_set.cast(),
        ] {
            typy_rt_decrement(object);
        }
        for object in [text_set.cast(), named, one] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_pair_is_in_a_view_of_items_only_when_both_parts_are() {
    let typed = dict(&[(1, 10)], false);
    let (one, ten, word_x) = (int(1), int(10), text("x"));
    // SAFETY: each object is live, and each is released.
    unsafe {
        let items = crate::dict::typy_rt_dict_view(typed, word(2));
        for (key, value) in [(one, word_x), (word_x, ten)] {
            let pair = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
            crate::list::typy_rt_list_append(pair, key.expose_provenance() as u64);
            crate::list::typy_rt_list_append(pair, value.expose_provenance() as u64);
            crate::list::typy_rt_tuple_seal(pair);
            assert!(!super::typy_rt_any_contains(items.cast(), pair.cast()).value);
            typy_rt_decrement(pair.cast());
        }
        for object in [items.cast(), typed.cast(), one, ten, word_x] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_dicts_of_one_key_type_and_two_value_types_compare_value_by_value() {
    let typed = dict(&[(1, 10)], false);
    let open_values = crate::dict::typy_rt_dict_new(
        word(ItemKind::Int as i64),
        0,
        word(i64::from(OPEN_ITEMS)),
        0,
        word(0),
    );
    let ten = int(10);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::dict::typy_rt_dict_set(
            open_values,
            word(1).cast_unsigned(),
            ten.expose_provenance() as u64,
        );
        assert!(crate::dict::typy_rt_dict_equal(typed, open_values));
        assert!(crate::dict::typy_rt_dict_equal(open_values, typed));
        for object in [typed.cast(), open_values.cast(), ten] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_larger_set_of_another_item_type_is_no_subset() {
    let typed_set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    let open_set = crate::set::typy_rt_set_new(word(i64::from(OPEN_ITEMS)), 0);
    let one = int(1);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::set::typy_rt_set_add(typed_set, word(1).cast_unsigned());
        crate::set::typy_rt_set_add(typed_set, word(2).cast_unsigned());
        crate::set::typy_rt_set_add(open_set, one.expose_provenance() as u64);
        let subset = word(3);
        assert!(!crate::set::typy_rt_set_compare(
            typed_set, open_set, subset
        ));
        assert!(crate::set::typy_rt_set_compare(open_set, typed_set, subset));
        for object in [typed_set.cast(), open_set.cast(), one] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_key_or_member_without_a_hash_raises_cpython_s_type_error() {
    let typed = dict(&[(1, 10)], false);
    let numbers = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    let list = int_list(&[1], false);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let pair = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
        let one = int(1);
        crate::list::typy_rt_list_append(pair, one.expose_provenance() as u64);
        crate::list::typy_rt_list_append(pair, list.expose_provenance() as u64);
        crate::list::typy_rt_tuple_seal(pair);
        let keys = crate::dict::typy_rt_dict_view(typed, word(0));
        let items = crate::dict::typy_rt_dict_view(typed, word(2));
        let key_pair = int_list(&[1, 2], true);
        let first_list = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
        crate::list::typy_rt_list_append(first_list, list.expose_provenance() as u64);
        crate::list::typy_rt_list_append(first_list, one.expose_provenance() as u64);
        crate::list::typy_rt_tuple_seal(first_list);
        let dict_key = "cannot use 'list' as a dict key (unhashable type: 'list')";
        let set_element = "cannot use 'list' as a set element (unhashable type: 'list')";
        let cases = [
            (
                super::typy_rt_any_get_item(typed.cast(), list).exception,
                dict_key,
            ),
            (
                super::typy_rt_any_contains(typed.cast(), list).exception,
                dict_key,
            ),
            (
                super::typy_rt_any_contains(numbers.cast(), list).exception,
                set_element,
            ),
            (
                super::typy_rt_any_contains(keys.cast(), list).exception,
                dict_key,
            ),
            (
                super::typy_rt_any_contains(items.cast(), first_list.cast()).exception,
                dict_key,
            ),
            (
                super::typy_rt_any_set_item(typed.cast(), pair.cast(), one).exception,
                "cannot use 'tuple' as a dict key (unhashable type: 'list')",
            ),
        ];
        for (exception, message) in cases {
            assert_eq!(raised(exception, ExceptionKind::TypeError), message);
        }
        assert!(!super::typy_rt_any_contains(numbers.cast(), numbers.cast()).value);
        assert!(!super::typy_rt_any_contains(items.cast(), key_pair).value);
        assert!(!super::typy_rt_any_contains(items.cast(), one).value);
        for object in [
            typed.cast(),
            numbers.cast(),
            list,
            pair.cast(),
            keys.cast(),
            items.cast(),
            key_pair,
            first_list.cast(),
            one,
        ] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_two_objects_order_as_cpython_orders_them_or_raise_type_error() {
    let (one, half, letter) = (int(1), crate::boxed::typy_rt_box_float(0.5), text("a"));
    let less = word(2);
    // SAFETY: each object is live, and each is released.
    unsafe {
        assert!(!super::typy_rt_any_order(one, half, less).value);
        assert!(super::typy_rt_any_order(half, one, less).value);
        let failed = super::typy_rt_any_order(one, letter, word(5));
        assert_eq!(
            raised(failed.exception, ExceptionKind::TypeError),
            "'>=' not supported between instances of 'int' and 'str'"
        );
        for object in [one, half, letter] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_slice_bound_is_none_an_int_or_a_bool() {
    let none = crate::boxed::typy_rt_box_none();
    let (two, truth, letter) = (int(2), crate::boxed::typy_rt_box_bool(true), text("a"));
    // SAFETY: each object is live, and each is released.
    unsafe {
        assert_eq!(super::typy_rt_any_slice_bound(none).value, 0);
        assert_eq!(super::typy_rt_any_slice_bound(two).value, word(2));
        assert_eq!(super::typy_rt_any_slice_bound(truth).value, word(1));
        let failed = super::typy_rt_any_slice_bound(letter);
        assert_eq!(
            raised(failed.exception, ExceptionKind::TypeError),
            "slice indices must be integers or have an __index__ method"
        );
        for object in [none, two, truth, letter] {
            typy_rt_decrement(object);
        }
    }
}
