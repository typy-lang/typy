//! Tests of items as objects and objects as items, for an `Any` value that holds a
//! collection (TYP-25, ADR-0126).

use super::super::item::OPEN_ITEMS;
use super::super::{ItemKind, ItemType};
use crate::boxed::{typy_rt_box_bool, typy_rt_box_float, typy_rt_box_int, typy_rt_box_none};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

#[test]
fn typ_25_an_item_held_by_value_becomes_a_boxed_object_and_back() {
    let int = ItemType::from(ItemKind::Int);
    let word = inline(7).unwrap();
    // SAFETY: the items are live values of their types, and each object is released.
    unsafe {
        let object = int.object(word.cast_unsigned());
        assert_eq!(int.taken(object), Some(word.cast_unsigned()));
        assert_eq!(ItemType::from(ItemKind::Float).taken(object), None);
        assert_eq!(
            ItemType::from(ItemKind::OptionalInt).taken(object),
            Some(word.cast_unsigned())
        );
        typy_rt_decrement(object);
        let float = ItemType::from(ItemKind::Float);
        let half = 0.5_f64.to_bits();
        let object = float.object(half);
        assert_eq!(float.taken(object), Some(half));
        typy_rt_decrement(object);
        let flag = ItemType::from(ItemKind::Bool);
        let object = flag.object(1);
        assert_eq!(flag.taken(object), Some(1));
        assert_eq!(int.taken(object), None);
        typy_rt_decrement(object);
    }
}

#[test]
fn typ_25_none_becomes_the_none_of_each_optional_kind() {
    let none = typy_rt_box_none();
    // SAFETY: `None` is immortal.
    unsafe {
        assert_eq!(ItemType::from(ItemKind::OptionalInt).taken(none), Some(0));
        assert_eq!(
            ItemType::from(ItemKind::OptionalFloat).taken(none),
            Some(super::NONE_FLOAT)
        );
        assert_eq!(ItemType::from(ItemKind::OptionalBool).taken(none), Some(2));
        assert_eq!(
            ItemType::from(ItemKind::OptionalObject).taken(none),
            Some(0)
        );
        assert_eq!(ItemType::from(ItemKind::NoneValue).taken(none), Some(0));
        assert_eq!(ItemType::from(ItemKind::Int).taken(none), None);
        let object = ItemType::from(ItemKind::OptionalInt).object(0);
        assert!(core::ptr::eq(object, none));
    }
}

#[test]
fn typ_25_objects_of_one_declared_type_take_nothing_and_open_items_take_any() {
    let text = crate::string::from_str("a").cast::<crate::header::ObjectHeader>();
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    // SAFETY: the string is live, and each reference is released.
    unsafe {
        assert_eq!(ItemType::from(ItemKind::Object).taken(text), None);
        let item = open.taken(text).unwrap();
        assert_eq!(item, text.expose_provenance() as u64);
        let object = open.object(item);
        assert!(core::ptr::eq(object, text));
        typy_rt_decrement(object);
        typy_rt_decrement(text);
        typy_rt_decrement(text);
        let boxed = typy_rt_box_int(inline(3).unwrap());
        let flag = typy_rt_box_bool(true);
        let float = typy_rt_box_float(1.5);
        assert!(open.taken(boxed).is_some());
        assert_eq!(ItemType::from(ItemKind::Int).taken(float), None);
        assert_eq!(ItemType::from(ItemKind::Int).taken(flag), None);
        for object in [boxed, boxed, float, flag] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_any_object_is_sought_among_object_items_and_a_number_among_numbers() {
    let text = crate::string::from_str("a").cast::<crate::header::ObjectHeader>();
    // SAFETY: each object is live, and each reference is released.
    unsafe {
        let boxed = typy_rt_box_int(inline(3).unwrap());
        let item = ItemType::from(ItemKind::Object).sought(text).unwrap();
        assert_eq!(item, text.expose_provenance() as u64);
        typy_rt_decrement(text);
        assert_eq!(ItemType::from(ItemKind::Int).sought(text), None);
        assert_eq!(
            ItemType::from(ItemKind::Int).sought(boxed),
            Some(inline(3).unwrap().cast_unsigned())
        );
        typy_rt_decrement(text);
        typy_rt_decrement(boxed);
    }
}

#[test]
fn typ_25_a_number_is_sought_among_numbers_of_another_type_by_its_value() {
    let int = ItemType::from(ItemKind::Int);
    let float = ItemType::from(ItemKind::Float);
    let boolean = ItemType::from(ItemKind::Bool);
    let optional = ItemType::from(ItemKind::OptionalFloat);
    let word = |value: i64| inline(value).unwrap().cast_unsigned();
    // SAFETY: each object is live, and each is released.
    unsafe {
        let cases = [
            (typy_rt_box_float(2.0), int, Some(word(2))),
            (typy_rt_box_float(2.5), int, None),
            (typy_rt_box_float(f64::INFINITY), int, None),
            (typy_rt_box_bool(true), int, Some(word(1))),
            (
                typy_rt_box_int(inline(3).unwrap()),
                float,
                Some(3.0_f64.to_bits()),
            ),
            (
                typy_rt_box_int(inline(3).unwrap()),
                optional,
                Some(3.0_f64.to_bits()),
            ),
            (typy_rt_box_bool(false), float, Some(0.0_f64.to_bits())),
            (typy_rt_box_int(inline(1).unwrap()), boolean, Some(1)),
            (typy_rt_box_int(inline(2).unwrap()), boolean, None),
            (typy_rt_box_float(0.0), boolean, Some(0)),
            (typy_rt_box_float(0.5), boolean, None),
            (typy_rt_box_none(), int, None),
            (
                typy_rt_box_float(1.0),
                ItemType::from(ItemKind::NoneValue),
                None,
            ),
            (
                typy_rt_box_int(inline(1).unwrap()),
                ItemType::from(ItemKind::NoneValue),
                None,
            ),
            (
                typy_rt_box_bool(true),
                ItemType::from(ItemKind::OptionalBool),
                Some(1),
            ),
            (
                typy_rt_box_none(),
                ItemType::from(ItemKind::OptionalBool),
                Some(2),
            ),
        ];
        for (object, item_type, expected) in cases {
            assert_eq!(item_type.sought(object), expected);
            typy_rt_decrement(object);
        }
        // 2**80, written by its bits: Miri gives `powi` a random error of a few units in the
        // last place, as the standard library allows.
        let two_to_80 = f64::from_bits(0x44F0_0000_0000_0000);
        let large = crate::float::typy_rt_float_to_int(two_to_80).value;
        let object = typy_rt_box_int(large);
        assert_eq!(float.sought(object), Some(two_to_80.to_bits()));
        assert_eq!(boolean.sought(object), None);
        typy_rt_decrement(object);
        crate::refcount::typy_rt_int_decrement(large);
        let huge = crate::int::typy_rt_int_power(word(10).cast_signed(), word(400).cast_signed());
        let object = typy_rt_box_int(huge.value);
        assert_eq!(float.sought(object), None);
        typy_rt_decrement(object);
        crate::refcount::typy_rt_int_decrement(huge.value);
    }
}
