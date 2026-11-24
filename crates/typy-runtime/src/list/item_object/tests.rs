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
