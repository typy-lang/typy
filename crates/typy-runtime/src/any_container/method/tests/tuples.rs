//! Tests of tuple objects looked for among tuples a typed collection holds by value, through
//! `in`, a dict's keys and the set methods (TYP-25).

use super::{call, int, objects, outcome, text, word};
use crate::header::ObjectHeader;
use crate::list::ItemKind;
use crate::refcount::typy_rt_decrement;
use crate::tuple::{Field, TupleType};

/// The descriptor of a tuple of two `int` values.
fn pair() -> *const TupleType {
    let fields = Box::leak(Box::new([
        Field::plain(ItemKind::Int, 0),
        Field::plain(ItemKind::Int, 8),
    ]));
    Box::leak(Box::new(TupleType {
        size: 16,
        length: 2,
        fields: fields.as_ptr(),
    }))
}

/// The descriptor of a tuple of a pair of `int` values and a `str`.
fn nested() -> *const TupleType {
    let fields = Box::leak(Box::new([
        Field {
            kind: ItemKind::Tuple as u32,
            offset: 0,
            tuple: pair(),
        },
        Field::plain(ItemKind::Object, 16),
    ]));
    Box::leak(Box::new(TupleType {
        size: 24,
        length: 2,
        fields: fields.as_ptr(),
    }))
}

/// Returns a tuple object of `items`, whose references it takes over.
fn tuple(items: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let list = objects(items);
    // SAFETY: the list was just made.
    unsafe { crate::list::typy_rt_tuple_seal(list) };
    list.cast()
}

/// Returns a set of tuples of the layout `descriptor`, holding a copy of each of `items`, each
/// the words of a tuple.
fn tuple_set(descriptor: *const TupleType, items: &[&[u64]]) -> *mut ObjectHeader {
    let set = crate::set::typy_rt_set_new(
        word(ItemKind::Tuple as i64),
        descriptor.expose_provenance() as u64,
    );
    for item in items {
        // SAFETY: the words are a live tuple of the layout; the set takes references of its own.
        unsafe { crate::set::typy_rt_set_add(set, item.as_ptr().expose_provenance() as u64) };
    }
    set.cast()
}

/// Returns whether `container` holds `value` through `Any`, and releases `value`.
fn holds(container: *mut ObjectHeader, value: *mut ObjectHeader) -> bool {
    // SAFETY: both are live; the value is owned here.
    unsafe {
        let found = crate::any_container::typy_rt_any_contains(container, value).value;
        typy_rt_decrement(value);
        found
    }
}

#[test]
fn typ_25_a_tuple_object_is_found_among_tuples_held_by_value() {
    let set = tuple_set(
        pair(),
        &[&[word(1).cast_unsigned(), word(2).cast_unsigned()]],
    );
    let half = || crate::boxed::typy_rt_box_float(2.0);
    assert!(holds(set, tuple(&[int(1), int(2)])));
    assert!(holds(
        set,
        tuple(&[crate::boxed::typy_rt_box_bool(true), half()])
    ));
    assert!(!holds(set, tuple(&[int(1), int(3)])));
    assert!(!holds(set, tuple(&[int(1), text("2")])));
    assert!(!holds(set, tuple(&[int(1)])));
    assert!(!holds(set, objects(&[int(1), int(2)]).cast()));
    assert_eq!(
        outcome(call(
            set,
            "difference",
            &[objects(&[tuple(&[int(1), half()])]).cast()],
            &[]
        )),
        "set()"
    );
    assert_eq!(
        outcome(call(set, "discard", &[tuple(&[int(1), int(2)])], &[])),
        "None"
    );
    assert!(!holds(set, tuple(&[int(1), int(2)])));
    // SAFETY: the set is live and owned here.
    unsafe { typy_rt_decrement(set) };
}

#[test]
fn typ_25_a_nested_tuple_object_is_found_by_each_of_its_items() {
    let letter = text("a");
    let item = [
        word(1).cast_unsigned(),
        word(2).cast_unsigned(),
        letter.expose_provenance() as u64,
    ];
    let set = tuple_set(nested(), &[&item]);
    let inner = || tuple(&[int(1), int(2)]);
    assert!(holds(set, tuple(&[inner(), text("a")])));
    assert!(!holds(set, tuple(&[inner(), text("b")])));
    assert!(!holds(set, tuple(&[tuple(&[int(1), int(5)]), text("a")])));
    assert!(!holds(set, tuple(&[int(1), text("a")])));
    let dict = crate::dict::typy_rt_dict_new(
        word(ItemKind::Tuple as i64),
        nested().expose_provenance() as u64,
        word(ItemKind::Int as i64),
        0,
        word(0),
    );
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::dict::typy_rt_dict_set(
            dict,
            item.as_ptr().expose_provenance() as u64,
            word(7).cast_unsigned(),
        );
        let key = tuple(&[inner(), text("a")]);
        let found = crate::any_container::typy_rt_any_get_item(dict.cast(), key);
        assert_eq!(outcome(found), "7");
        for object in [key, dict.cast(), set, letter] {
            typy_rt_decrement(object);
        }
    }
}
