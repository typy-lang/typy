//! Tests of the methods of a list and a tuple an `Any` value holds.

use super::{call, int, ints, objects, outcome, release, says, shown, text, word};
use crate::header::ObjectHeader;

#[test]
fn typ_25_a_list_of_ints_takes_ints_and_refuses_other_values() {
    let list = ints(&[3, 1]);
    let refused = "TypeError: this list holds items of one declared type, which takes no str \
                   through Any";
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 6] = [
        ("append", vec![int(4)], "None"),
        ("append", vec![text("a")], refused),
        ("insert", vec![int(0), int(9)], "None"),
        ("insert", vec![int(-1), int(7)], "None"),
        (
            "insert",
            vec![text("a"), int(1)],
            "TypeError: 'str' object cannot be interpreted as an integer",
        ),
        ("insert", vec![int(0), text("x")], refused),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(list, name, &arguments), expected, "{name}");
    }
    assert_eq!(shown(list), "[9, 3, 1, 7, 4]");
    release(&[list]);
}

#[test]
fn typ_25_extend_takes_each_item_of_an_iterable_the_list_takes() {
    let list = ints(&[1]);
    let same = ints(&[2]);
    // SAFETY: the range is new and owned by the call's arguments.
    let range = unsafe { crate::range::object::typy_rt_range_new(word(3), word(5), word(1)) }.value;
    let words = objects(&[text("x")]);
    assert_eq!(says(list, "extend", &[same]), "None");
    assert_eq!(says(list, "extend", &[range.cast()]), "None");
    assert_eq!(
        says(list, "extend", &[words.cast()]),
        "TypeError: this list holds items of one declared type, which takes no str through Any"
    );
    assert_eq!(
        says(list, "extend", &[int(5)]),
        "TypeError: 'int' object is not iterable"
    );
    assert_eq!(shown(list), "[1, 2, 3, 4]");
    let open = objects(&[int(1)]);
    let mixed = objects(&[text("y"), int(2)]);
    assert_eq!(says(open.cast(), "extend", &[mixed.cast()]), "None");
    assert_eq!(shown(open.cast()), "[1, 'y', 2]");
    release(&[list, open.cast()]);
}

#[test]
fn typ_25_remove_pop_index_and_count_find_items_as_equality_does() {
    let list = ints(&[5, 6, 5, 7]);
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 14] = [
        ("count", vec![int(5)], "2"),
        ("count", vec![text("5")], "0"),
        ("index", vec![int(5)], "0"),
        ("index", vec![int(5), int(1)], "2"),
        ("index", vec![int(5), int(-2)], "2"),
        (
            "index",
            vec![int(7), int(0), int(-1)],
            "ValueError: list.index(x): x not in list",
        ),
        ("index", vec![int(6), int(-100), int(100)], "1"),
        (
            "index",
            vec![int(5), text("a")],
            "TypeError: slice indices must be integers or have an __index__ method",
        ),
        ("remove", vec![int(6)], "None"),
        (
            "remove",
            vec![int(9)],
            "ValueError: list.remove(x): x not in list",
        ),
        ("pop", vec![], "7"),
        ("pop", vec![int(0)], "5"),
        (
            "pop",
            vec![text("a")],
            "TypeError: 'str' object cannot be interpreted as an integer",
        ),
        ("pop", vec![int(9)], "IndexError: pop index out of range"),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(list, name, &arguments), expected, "{name}");
    }
    assert_eq!(shown(list), "[5]");
    // SAFETY: the integer is new, and the argument list takes it over.
    let large = unsafe {
        let power = crate::int::typy_rt_int_power(word(10), word(30)).value;
        let boxed = crate::boxed::typy_rt_box_int(power);
        crate::refcount::typy_rt_int_decrement(power);
        boxed
    };
    assert_eq!(says(list, "index", &[int(5), int(0), large]), "0");
    let tuple = ints(&[1]);
    // SAFETY: the list was just made.
    unsafe { crate::list::typy_rt_tuple_seal(tuple.cast()) };
    assert_eq!(says(tuple, "index", &[int(1)]), "0");
    assert_eq!(says(tuple, "count", &[int(1)]), "1");
    assert_eq!(
        says(tuple, "index", &[int(2)]),
        "ValueError: tuple.index(x): x not in tuple"
    );
    assert_eq!(
        says(tuple, "append", &[int(2)]),
        "AttributeError: 'tuple' object has no attribute 'append'"
    );
    release(&[list, tuple]);
}

#[test]
fn typ_25_clear_reverse_copy_and_sort_change_or_copy_the_list() {
    let list = ints(&[2, 3, 1]);
    assert_eq!(says(list, "reverse", &[]), "None");
    assert_eq!(shown(list), "[1, 3, 2]");
    assert_eq!(says(list, "copy", &[]), "[1, 3, 2]");
    assert_eq!(says(list, "sort", &[]), "None");
    assert_eq!(shown(list), "[1, 2, 3]");
    assert_eq!(
        outcome(call(list, "sort", &[], &[("reverse", int(1))])),
        "None"
    );
    assert_eq!(shown(list), "[3, 2, 1]");
    // CPython 3.12 and later read `reverse` by its truth.
    assert_eq!(
        outcome(call(list, "sort", &[], &[("reverse", text(""))])),
        "None"
    );
    assert_eq!(shown(list), "[1, 2, 3]");
    assert_eq!(
        outcome(call(list, "sort", &[], &[("reverse", text("a"))])),
        "None"
    );
    assert_eq!(shown(list), "[3, 2, 1]");
    assert_eq!(says(list, "clear", &[]), "None");
    assert_eq!(shown(list), "[]");
    assert_eq!(says(list, "pop", &[]), "IndexError: pop from empty list");
    let mixed = objects(&[int(2), text("a")]);
    assert_eq!(
        says(mixed.cast(), "sort", &[]),
        "TypeError: '<' not supported between instances of 'str' and 'int'"
    );
    release(&[list, mixed.cast()]);
}

#[test]
fn typ_25_sort_takes_a_key_of_none_and_index_a_start_past_the_front() {
    let list = ints(&[3, 1, 2]);
    let none = crate::boxed::typy_rt_box_none();
    assert_eq!(outcome(call(list, "sort", &[], &[("key", none)])), "None");
    assert_eq!(shown(list), "[1, 2, 3]");
    let large = crate::int::value::Integer::from_i128(-(1 << 100)).into_word();
    // SAFETY: the word is new, and the box takes a reference of its own.
    let far = unsafe {
        let boxed = crate::boxed::typy_rt_box_int(large);
        crate::refcount::typy_rt_int_decrement(large);
        boxed
    };
    // A start far below the front, as `[1, 2, 3].index(1, -10**30)`, starts at the front.
    assert_eq!(says(list, "index", &[int(1), far]), "0");
    release(&[list]);
}

#[test]
fn typ_25_a_list_is_sorted_by_the_keys_the_program_computed() {
    let list = ints(&[3, 1, 2]);
    let truth = crate::boxed::typy_rt_box_bool(true);
    let none = crate::boxed::typy_rt_box_none();
    let sorted = |reverse: *mut ObjectHeader, keys: &[*mut ObjectHeader]| {
        let keys = objects(keys);
        // SAFETY: the list, `reverse` and the keys are live; the keys are released.
        unsafe {
            let result = super::super::list_methods::typy_rt_any_sort_keyed(list, reverse, keys);
            crate::refcount::typy_rt_decrement(keys.cast());
            outcome(result)
        }
    };
    assert_eq!(sorted(none, &[int(0), int(2), int(1)]), "None");
    assert_eq!(shown(list), "[3, 2, 1]");
    assert_eq!(sorted(truth, &[int(0), int(2), int(1)]), "None");
    assert_eq!(shown(list), "[2, 1, 3]");
    assert_eq!(
        sorted(none, &[int(0), text("a"), int(1)]),
        "TypeError: '<' not supported between instances of 'str' and 'int'"
    );
    assert_eq!(
        sorted(none, &[int(0)]),
        "ValueError: list modified during sort"
    );
    release(&[list, truth, none]);
}
