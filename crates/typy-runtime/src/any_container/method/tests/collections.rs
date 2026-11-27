//! Tests of the methods of a dict and a set an `Any` value holds.

use super::{call, int, int_dict, int_set, ints, objects, outcome, release, says, shown, text};
use crate::header::ObjectHeader;

#[test]
fn typ_25_a_dict_gives_views_values_and_defaults_by_its_keys() {
    let dict = int_dict(&[(1, 10), (2, 20)]);
    let unhashable = "TypeError: cannot use 'list' as a dict key (unhashable type: 'list')";
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 13] = [
        ("keys", vec![], "dict_keys([1, 2])"),
        ("values", vec![], "dict_values([10, 20])"),
        ("items", vec![], "dict_items([(1, 10), (2, 20)])"),
        ("get", vec![int(1)], "10"),
        ("get", vec![int(3)], "None"),
        ("get", vec![text("a"), int(0)], "0"),
        ("get", vec![ints(&[1])], unhashable),
        ("pop", vec![int(1)], "10"),
        ("pop", vec![int(1)], "KeyError: 1"),
        ("pop", vec![int(1), text("d")], "'d'"),
        ("pop", vec![ints(&[1])], unhashable),
        ("popitem", vec![], "(2, 20)"),
        (
            "popitem",
            vec![],
            "KeyError: 'popitem(): dictionary is empty'",
        ),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(dict, name, &arguments), expected, "{name}");
    }
    // An empty dict gives the default without hashing the key, as CPython does.
    assert_eq!(says(dict, "pop", &[ints(&[1]), int(0)]), "0");
    release(&[dict]);
}

#[test]
fn typ_25_setdefault_and_update_write_entries_the_dict_s_kinds_take() {
    let dict = int_dict(&[(1, 10)]);
    let refused = |kind: &str| {
        format!(
            "TypeError: this dict holds items of one declared type, which takes no {kind} \
             through Any"
        )
    };
    let pairs = objects(&[objects(&[int(6), int(60)]).cast()]);
    let long = objects(&[ints(&[1, 2, 3])]);
    let flat = objects(&[int(5)]);
    let unhashable = objects(&[objects(&[ints(&[1]), int(2)]).cast()]);
    let cases: [(&str, Vec<*mut ObjectHeader>, String); 10] = [
        ("setdefault", vec![int(1), int(0)], "10".to_owned()),
        ("setdefault", vec![int(3), int(30)], "30".to_owned()),
        ("setdefault", vec![int(4)], refused("NoneType")),
        ("setdefault", vec![text("x"), int(1)], refused("str")),
        ("update", vec![int_dict(&[(5, 50)])], "None".to_owned()),
        ("update", vec![pairs.cast()], "None".to_owned()),
        (
            "update",
            vec![long.cast()],
            "ValueError: dictionary update sequence element #0 has length 3; 2 is required"
                .to_owned(),
        ),
        (
            "update",
            vec![flat.cast()],
            "TypeError: object is not iterable".to_owned(),
        ),
        (
            "update",
            vec![int(7)],
            "TypeError: 'int' object is not iterable".to_owned(),
        ),
        (
            "update",
            vec![unhashable.cast()],
            "TypeError: cannot use 'list' as a dict key (unhashable type: 'list')".to_owned(),
        ),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(dict, name, &arguments), expected, "{name}");
    }
    assert_eq!(shown(dict), "{1: 10, 3: 30, 5: 50, 6: 60}");
    assert_eq!(
        outcome(call(dict, "update", &[], &[("a", int(1))])),
        refused("str")
    );
    assert_eq!(says(dict, "copy", &[]), "{1: 10, 3: 30, 5: 50, 6: 60}");
    assert_eq!(says(dict, "clear", &[]), "None");
    assert_eq!(shown(dict), "{}");
    let open = crate::dict::typy_rt_dict_new(
        super::word(i64::from(crate::list::OPEN_ITEMS)),
        0,
        super::word(i64::from(crate::list::OPEN_ITEMS)),
        0,
        super::word(0),
    )
    .cast();
    assert_eq!(outcome(call(open, "update", &[], &[("a", int(1))])), "None");
    assert_eq!(says(open, "setdefault", &[text("b")]), "None");
    assert_eq!(shown(open), "{'a': 1, 'b': None}");
    release(&[dict, open]);
}

#[test]
fn typ_25_a_value_no_item_of_the_set_equals_decides_subset_and_disjoint_as_cpython_does() {
    let set = int_set(&[1]);
    let cases = [
        ("issubset", vec![text("a")], "False"),
        ("issubset", vec![int(1), text("a")], "True"),
        ("isdisjoint", vec![text("a")], "True"),
    ];
    for (name, items, expected) in cases {
        let other = objects(&items).cast();
        assert_eq!(says(set, name, &[other]), expected, "{name}");
    }
    release(&[set]);
}

#[test]
fn typ_25_a_set_adds_and_removes_items_its_kind_holds() {
    let set = int_set(&[1, 2]);
    let unhashable = "TypeError: cannot use 'list' as a set element (unhashable type: 'list')";
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 11] = [
        ("add", vec![int(3)], "None"),
        (
            "add",
            vec![text("a")],
            "TypeError: this set holds items of one declared type, which takes no str through Any",
        ),
        ("add", vec![ints(&[1])], unhashable),
        ("remove", vec![int(3)], "None"),
        ("remove", vec![int(9)], "KeyError: 9"),
        ("remove", vec![text("a")], "KeyError: 'a'"),
        ("remove", vec![int_set(&[1])], "KeyError: {1}"),
        ("remove", vec![ints(&[1])], unhashable),
        ("discard", vec![int(9)], "None"),
        ("discard", vec![int(2)], "None"),
        ("discard", vec![int_set(&[1])], "None"),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(set, name, &arguments), expected, "{name}");
    }
    assert_eq!(shown(set), "{1}");
    assert_eq!(says(set, "copy", &[]), "{1}");
    assert_eq!(says(set, "pop", &[]), "1");
    assert_eq!(says(set, "pop", &[]), "KeyError: 'pop from an empty set'");
    assert_eq!(says(set, "add", &[int(4)]), "None");
    assert_eq!(says(set, "clear", &[]), "None");
    assert_eq!(shown(set), "set()");
    release(&[set]);
}

/// Returns the items of a set's text, sorted, or the text itself for any other result.
fn sorted(text: &str) -> Vec<String> {
    let Some(inner) = text
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return vec![text.to_owned()];
    };
    let mut items: Vec<String> = inner.split(", ").map(str::to_owned).collect();
    items.sort();
    items
}

#[test]
fn typ_25_set_algebra_takes_any_iterable_of_hashable_items() {
    let set = int_set(&[1, 2, 3]);
    let words = || objects(&[text("a")]).cast::<ObjectHeader>();
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 15] = [
        ("union", vec![], "{1, 2, 3}"),
        ("union", vec![ints(&[4]), int_set(&[5])], "{1, 2, 3, 4, 5}"),
        ("union", vec![words()], "{'a', 1, 2, 3}"),
        (
            "union",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        (
            "union",
            vec![objects(&[ints(&[1])]).cast()],
            "TypeError: cannot use 'list' as a set element (unhashable type: 'list')",
        ),
        (
            "intersection",
            vec![objects(&[int(1), text("x"), int(3)]).cast()],
            "{1, 3}",
        ),
        ("intersection", vec![ints(&[1, 2]), ints(&[2])], "{2}"),
        (
            "intersection",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        ("difference", vec![ints(&[1]), words()], "{2, 3}"),
        ("symmetric_difference", vec![ints(&[1, 9])], "{2, 3, 9}"),
        ("symmetric_difference", vec![words()], "{'a', 1, 2, 3}"),
        (
            "symmetric_difference",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        ("issubset", vec![ints(&[1, 2, 3, 4])], "True"),
        (
            "issuperset",
            vec![objects(&[int(1), text("a")]).cast()],
            "False",
        ),
        (
            "isdisjoint",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
    ];
    // A set's order follows the hashes of its items, and CPython's hash of a `str` changes
    // from run to run, so each result is compared as its sorted items.
    for (name, arguments, expected) in cases {
        assert_eq!(
            sorted(&says(set, name, &arguments)),
            sorted(expected),
            "{name}"
        );
    }
    assert_eq!(says(set, "issuperset", &[ints(&[1, 2])]), "True");
    assert_eq!(says(set, "isdisjoint", &[ints(&[9])]), "True");
    assert_eq!(shown(set), "{1, 2, 3}");
    release(&[set]);
}

#[test]
fn typ_25_set_updates_change_the_set_in_place() {
    let set = int_set(&[1, 2, 3]);
    let refused =
        "TypeError: this set holds items of one declared type, which takes no str through Any";
    let cases: [(&str, Vec<*mut ObjectHeader>, &str); 10] = [
        ("update", vec![ints(&[4]), ints(&[5])], "None"),
        ("update", vec![objects(&[text("a")]).cast()], refused),
        (
            "update",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        ("symmetric_difference_update", vec![ints(&[1, 9])], "None"),
        ("intersection_update", vec![ints(&[2, 3, 4, 9])], "None"),
        (
            "intersection_update",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        ("difference_update", vec![ints(&[9]), ints(&[4])], "None"),
        (
            "difference_update",
            vec![int(5)],
            "TypeError: 'int' object is not iterable",
        ),
        (
            "symmetric_difference_update",
            vec![objects(&[text("a")]).cast()],
            refused,
        ),
        ("intersection_update", vec![], "None"),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(says(set, name, &arguments), expected, "{name}");
    }
    assert_eq!(shown(set), "{2, 3}");
    release(&[set]);
}
