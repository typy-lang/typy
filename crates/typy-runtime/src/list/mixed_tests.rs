//! Tests of object items of different types, as a union of objects holds them: each type is
//! equal only to objects of its own type, unless a class's `__eq__` says otherwise (TYP-14).

use super::{ItemKind, ItemType};
use crate::string::from_str;

/// Returns a `bytes` with the bytes of `text`, which is ASCII.
fn bytes_of(text: &str) -> u64 {
    let object = from_str(text);
    // SAFETY: the string was just made, one byte per code point, and nothing else refers to it.
    unsafe { (*object).header.type_id = crate::header::BYTES_TYPE_ID };
    object.expose_provenance() as u64
}

#[test]
fn a_str_and_bytes_of_the_same_text_are_not_equal() {
    let text = from_str("a").expose_provenance() as u64;
    let same = from_str("a").expose_provenance() as u64;
    let raw = bytes_of("a");
    let objects = ItemType::from(ItemKind::Object);
    // SAFETY: each item is a live object until it is released below.
    unsafe {
        assert!(objects.equal(text, same));
        assert!(!objects.equal(text, raw));
        assert!(!objects.equal(raw, text));
        for item in [text, same, raw] {
            objects.release(item);
        }
    }
}

/// The descriptor of an `int | float | str | bool` union: a tag, then a slot for each member.
fn union_type() -> ItemType {
    use crate::tuple::{Field, TupleType};
    let field = |kind: ItemKind, offset: u32| Field {
        kind: kind as u32,
        offset,
        tuple: core::ptr::null(),
    };
    let fields = Box::leak(Box::new([
        field(ItemKind::Int, 0),
        field(ItemKind::Int, 8),
        field(ItemKind::Float, 16),
        field(ItemKind::Object, 24),
        field(ItemKind::Bool, 32),
    ]));
    let union = Box::leak(Box::new(TupleType {
        size: 40,
        length: 5,
        fields: fields.as_ptr(),
    }));
    ItemType::of(ItemKind::Union as u32, union)
}

fn word(value: i64) -> u64 {
    crate::word::inline(value).unwrap().cast_unsigned()
}

#[test]
fn a_union_item_is_the_member_its_tag_names() {
    let item_type = union_type();
    let text = from_str("a").expose_provenance() as u64;
    let one = [word(0), word(1), 0, 0, 0];
    let one_float = [word(1), word(0), 1.0_f64.to_bits(), 0, 0];
    let half = [word(1), word(0), 0.5_f64.to_bits(), 0, 0];
    let string = [word(2), word(0), 0, text, 0];
    let truth = [word(3), word(0), 0, 0, 1];
    let address = |words: &[u64; 5]| words.as_ptr().expose_provenance() as u64;
    let list = super::new_list(item_type, 0);
    // SAFETY: the list and each union are live; the list adds its own references.
    unsafe {
        for each in [&one, &half, &string, &truth] {
            super::typy_rt_list_append(list, address(each));
        }
        let written = super::typy_rt_list_repr(list).value;
        let shown: String = (0..crate::string::length(written))
            .map(|index| char::from_u32(crate::string::code_point(written, index)).unwrap())
            .collect();
        assert_eq!(shown, "[1, 0.5, 'a', True]");
        crate::refcount::typy_rt_decrement(written.cast());
        crate::refcount::typy_rt_decrement(list.cast());
        // Members compare as CPython compares them: 1 == 1.0 == True, and 'a' is no number.
        assert!(item_type.equal(address(&one), address(&one_float)));
        assert!(item_type.equal(address(&one), address(&truth)));
        assert!(item_type.equal(address(&truth), address(&one_float)));
        assert!(!item_type.equal(address(&one), address(&half)));
        assert!(!item_type.equal(address(&string), address(&one)));
        assert_eq!(
            item_type.hash(address(&one)),
            item_type.hash(address(&one_float))
        );
        assert!(item_type.is_true(address(&string)));
        crate::refcount::typy_rt_decrement(core::ptr::with_exposed_provenance_mut(
            usize::try_from(text).unwrap(),
        ));
    }
}

#[test]
fn an_int_equals_only_a_whole_finite_float_of_its_value() {
    let item_type = union_type();
    let address = |words: &[u64; 5]| words.as_ptr().expose_provenance() as u64;
    let three = [word(0), word(3), 0, 0, 0];
    let float = |value: f64| [word(1), word(0), value.to_bits(), 0, 0];
    // SAFETY: each union is live and holds only uncounted values.
    unsafe {
        assert!(item_type.equal(address(&three), address(&float(3.0))));
        for other in [3.5, f64::INFINITY, f64::NAN, 1e19] {
            assert!(
                !item_type.equal(address(&three), address(&float(other))),
                "{other}"
            );
        }
    }
}

#[test]
fn an_optional_compares_with_another_type_as_the_value_it_holds() {
    let optional = ItemType::from(ItemKind::OptionalInt);
    let none = ItemType::from(ItemKind::NoneValue);
    let int = ItemType::from(ItemKind::Int);
    let float = ItemType::from(ItemKind::Float);
    // SAFETY: each item is a live value of its type; an `int | None` holds 0 for `None`.
    unsafe {
        assert!(super::values_equal(optional, 0, none, 0));
        assert!(super::values_equal(none, 0, optional, 0));
        assert!(!super::values_equal(optional, word(3), none, 0));
        assert!(super::values_equal(optional, word(3), int, word(3)));
        assert!(super::values_equal(
            float,
            3.0_f64.to_bits(),
            optional,
            word(3)
        ));
        assert!(!super::values_equal(optional, 0, int, word(0)));
    }
}

#[test]
fn typ_25_open_items_are_objects_a_list_keeps_as_open() {
    let open = ItemType::of(super::item::OPEN_ITEMS, core::ptr::null());
    assert!(open.is_open());
    assert_eq!(open.kind(), ItemKind::Object);
    assert_eq!(open.code(), super::item::OPEN_ITEMS);
    assert!(!ItemType::from(ItemKind::Object).is_open());
    let list = super::new_list(open, 0);
    // SAFETY: the list was just made, and nothing else refers to it.
    unsafe {
        assert_eq!((*list).kind, super::item::OPEN_ITEMS);
        assert!((*list).item_type().is_open());
        crate::refcount::typy_rt_decrement(list.cast());
    }
}

#[test]
fn typ_25_an_object_item_equals_an_item_held_by_value_as_the_objects_do() {
    let int = ItemType::from(ItemKind::Int);
    let objects = ItemType::of(super::item::OPEN_ITEMS, core::ptr::null());
    let three = crate::word::inline(3).unwrap().cast_unsigned();
    // SAFETY: each item is live, and each object is released.
    unsafe {
        let boxed = crate::boxed::typy_rt_box_int(three.cast_signed());
        let item = boxed.expose_provenance() as u64;
        assert!(super::values_equal(objects, item, int, three));
        assert!(super::values_equal(int, three, objects, item));
        let text = from_str("3").expose_provenance() as u64;
        assert!(!super::values_equal(objects, text, int, three));
        crate::refcount::typy_rt_decrement(boxed);
        crate::refcount::typy_rt_decrement(core::ptr::with_exposed_provenance_mut::<
            crate::header::ObjectHeader,
        >(usize::try_from(text).unwrap()));
    }
}

#[test]
fn typ_25_lists_of_two_item_types_compare_item_by_item() {
    let word = |value: i64| crate::word::inline(value).unwrap();
    let typed = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    let open = crate::list::typy_rt_list_new(word(i64::from(super::item::OPEN_ITEMS)), word(0), 0);
    // SAFETY: each list is live, and each object is released.
    unsafe {
        for value in [1, 2] {
            crate::list::typy_rt_list_append(typed, word(value).cast_unsigned());
            let boxed = crate::boxed::typy_rt_box_int(word(value));
            crate::list::typy_rt_list_append(open, boxed.expose_provenance() as u64);
            crate::refcount::typy_rt_decrement(boxed);
        }
        assert!(crate::list::typy_rt_list_equal(typed, open));
        assert!(crate::list::typy_rt_list_equal(open, typed));
        crate::list::typy_rt_list_append(typed, word(3).cast_unsigned());
        assert!(!crate::list::typy_rt_list_equal(typed, open));
        crate::refcount::typy_rt_decrement(typed.cast());
        crate::refcount::typy_rt_decrement(open.cast());
    }
}

#[test]
fn typ_25_a_union_compares_with_a_value_of_another_type_as_the_member_it_holds() {
    let union = union_type();
    let float = ItemType::from(ItemKind::Float);
    let int = ItemType::from(ItemKind::Int);
    let one = [word(0), word(1), 0, 0, 0];
    let address = one.as_ptr().expose_provenance() as u64;
    // SAFETY: the union is live and holds only uncounted values.
    unsafe {
        assert!(super::values_equal(
            union,
            address,
            float,
            1.0_f64.to_bits()
        ));
        assert!(super::values_equal(
            float,
            1.0_f64.to_bits(),
            union,
            address
        ));
        assert!(!super::values_equal(int, word(2), union, address));
    }
}

#[test]
fn typ_25_tuples_of_two_layouts_and_two_lengths_are_not_equal() {
    use crate::tuple::{Field, TupleType};
    let pair_fields = [
        Field::plain(ItemKind::Int, 0),
        Field::plain(ItemKind::Int, 8),
    ];
    let triple_fields = [
        Field::plain(ItemKind::Int, 0),
        Field::plain(ItemKind::Int, 8),
        Field::plain(ItemKind::Float, 16),
    ];
    let pair = TupleType {
        size: 16,
        length: 2,
        fields: pair_fields.as_ptr(),
    };
    let triple = TupleType {
        size: 24,
        length: 3,
        fields: triple_fields.as_ptr(),
    };
    let (two, three) = ([word(1), word(2)], [word(1), word(2), 3.0_f64.to_bits()]);
    let address = |words: &[u64]| words.as_ptr().expose_provenance() as u64;
    // SAFETY: each tuple is live and holds only uncounted values.
    unsafe {
        // `(1, 2) == (1, 2, 3.0)` is false, as the lengths differ.
        assert!(!super::values_equal(
            ItemType::tuple(&raw const pair),
            address(&two),
            ItemType::tuple(&raw const triple),
            address(&three)
        ));
    }
}
