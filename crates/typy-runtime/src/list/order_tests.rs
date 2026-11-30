//! Tests of ordering object items of different types, as an `object` or an `Any` value holds
//! them: one type through its function, numbers by their values, and any other pair with
//! CPython's `TypeError` left with the runtime (TYP-25, ADR-0039).

use super::{ItemKind, ItemType};
use crate::boxed::{typy_rt_box_bool, typy_rt_box_float, typy_rt_box_int, typy_rt_box_none};
use crate::exception::ExceptionKind;
use crate::header::ObjectHeader;
use crate::refcount::typy_rt_decrement;
use crate::tuple::TupleType;
use crate::type_object::{OBJECT, TypeObject};
use crate::word::inline;

/// The code of `<`, as an `int` word.
fn less() -> i64 {
    inline(2).unwrap()
}

/// Returns `object` as an object item.
fn item(object: *mut ObjectHeader) -> u64 {
    object.expose_provenance() as u64
}

/// Returns the text of the exception the runtime keeps, and clears it, or `None`.
fn pending_text() -> Option<String> {
    let exception = crate::slot::or_pending(core::ptr::null_mut());
    if exception.is_null() {
        return None;
    }
    // SAFETY: the exception is live, and its reference passes here.
    unsafe {
        assert_eq!((*exception).kind(), ExceptionKind::TypeError);
        let text = crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value;
        let found = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        typy_rt_decrement(exception.cast());
        Some(found)
    }
}

#[test]
fn typ_25_numbers_of_different_types_order_by_their_values() {
    let objects = ItemType::from(ItemKind::Object);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let one = typy_rt_box_int(inline(1).unwrap());
        let half = typy_rt_box_float(1.5);
        let truth = typy_rt_box_bool(true);
        let two = typy_rt_box_float(2.0);
        let cases = [
            (one, half, true),
            (half, one, false),
            (truth, half, true),
            (half, two, true),
            (two, half, false),
            (one, truth, false),
        ];
        for (left, right, expected) in cases {
            assert_eq!(objects.order(item(left), item(right), less()), expected);
        }
        assert_eq!(pending_text(), None);
        for object in [one, half, truth, two] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_objects_of_unrelated_types_leave_cpython_s_type_error() {
    let objects = ItemType::from(ItemKind::Object);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let text = crate::string::from_str("a").cast::<ObjectHeader>();
        let other = crate::string::from_str("b").cast::<ObjectHeader>();
        let one = typy_rt_box_int(inline(1).unwrap());
        let none = typy_rt_box_none();
        assert!(objects.order(item(text), item(other), less()));
        assert!(!objects.order(item(text), item(one), less()));
        assert_eq!(
            pending_text().as_deref(),
            Some("'<' not supported between instances of 'str' and 'int'")
        );
        assert!(!objects.order(item(one), item(none), inline(5).unwrap()));
        assert_eq!(
            pending_text().as_deref(),
            Some("'>=' not supported between instances of 'int' and 'NoneType'")
        );
        for object in [text, other, one, none] {
            typy_rt_decrement(object);
        }
    }
}

/// Orders every two instances as less, as a class's `__lt__` that returns `True` would.
unsafe extern "C" fn always_less(_: *mut ObjectHeader, _: *mut ObjectHeader, _: i64) -> bool {
    true
}

#[test]
fn typ_25_instances_of_a_class_and_its_derived_class_order_through_its_function() {
    let layout: &'static TupleType = Box::leak(Box::new(TupleType {
        size: 0,
        length: 0,
        fields: core::ptr::null(),
    }));
    let mut base = TypeObject::new("Base", &raw const OBJECT);
    base.fields = layout;
    base.order = Some(always_less);
    let base: &'static TypeObject = Box::leak(Box::new(base));
    let mut derived = TypeObject::new("Derived", base);
    derived.fields = layout;
    let derived: &'static TypeObject = Box::leak(Box::new(derived));
    let mut other = TypeObject::new("Other", &raw const OBJECT);
    other.fields = layout;
    other.order = Some(always_less);
    let other: &'static TypeObject = Box::leak(Box::new(other));
    let objects = ItemType::from(ItemKind::Object);
    // SAFETY: each instance is live, and each is released.
    unsafe {
        let [first, second, third] = [base, derived, other]
            .map(|class| crate::instance::typy_rt_instance_new(class).cast::<ObjectHeader>());
        assert!(objects.order(item(first), item(second), less()));
        assert_eq!(pending_text(), None);
        assert!(!objects.order(item(first), item(third), less()));
        assert_eq!(
            pending_text().as_deref(),
            Some("'<' not supported between instances of 'Base' and 'Other'")
        );
        for object in [first, second, third] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_an_instance_of_a_derived_class_orders_through_the_function_it_inherits() {
    let layout: &'static TupleType = Box::leak(Box::new(TupleType {
        size: 0,
        length: 0,
        fields: core::ptr::null(),
    }));
    let mut base = TypeObject::new("Base", &raw const OBJECT);
    base.fields = layout;
    base.order = Some(always_less);
    let base: &'static TypeObject = Box::leak(Box::new(base));
    // A class that inherits `__lt__` holds its base's function in its own type object.
    let mut derived = TypeObject::new("Derived", base);
    derived.fields = layout;
    derived.order = Some(always_less);
    let derived: &'static TypeObject = Box::leak(Box::new(derived));
    let objects = ItemType::from(ItemKind::Object);
    // SAFETY: each instance is live, and each is released.
    unsafe {
        let [first, second] = [derived, base]
            .map(|class| crate::instance::typy_rt_instance_new(class).cast::<ObjectHeader>());
        assert!(objects.order(item(first), item(second), less()));
        assert_eq!(pending_text(), None);
        for object in [first, second] {
            typy_rt_decrement(object);
        }
    }
}

/// Returns a list of `kind` holding `items`, taking a reference of its own to each object.
fn list_of(kind: u32, items: &[u64]) -> *mut super::ListObject {
    let list = super::new_list(ItemType::of(kind, core::ptr::null()), items.len());
    for item in items {
        // SAFETY: each item is live, of the list's kind.
        unsafe { super::push_retained(list, *item) };
    }
    list
}

#[test]
fn typ_25_lists_of_two_item_types_order_by_their_first_unequal_items() {
    let word = |value: i64| inline(value).unwrap().cast_unsigned();
    let ints = list_of(ItemKind::Int as u32, &[word(1), word(3)]);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let (one, half, letter) = (
            typy_rt_box_int(inline(1).unwrap()),
            typy_rt_box_float(2.5),
            crate::string::from_str("a").cast::<ObjectHeader>(),
        );
        let numbers = list_of(super::OPEN_ITEMS, &[item(one), item(half)]);
        let words = list_of(super::OPEN_ITEMS, &[item(one), item(letter)]);
        assert!(super::typy_rt_list_compare(numbers, ints, less()));
        assert!(!super::typy_rt_list_compare(ints, numbers, less()));
        assert_eq!(pending_text(), None);
        assert!(super::typy_rt_list_compare(
            numbers,
            ints,
            inline(1).unwrap()
        ));
        assert!(!super::typy_rt_list_compare(words, ints, less()));
        assert_eq!(
            pending_text().as_deref(),
            Some("'<' not supported between instances of 'str' and 'int'")
        );
        for object in [ints.cast(), numbers.cast(), words.cast(), one, half, letter] {
            typy_rt_decrement(object);
        }
    }
}
