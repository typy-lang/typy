//! Tests of the iterator that gives each item of another as an object, for an `Any` value
//! a program goes over (TYP-25).

use crate::exception::ExceptionKind;
use crate::header::ObjectHeader;
use crate::list::{ItemKind, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// Returns the `int` word of `value`.
fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns each item `object` gives through `Any`, as text, then releases the iterator.
fn items(object: *mut ObjectHeader) -> Vec<String> {
    // SAFETY: the object is live; each item is borrowed until the next step.
    unsafe {
        let iterator = super::typy_rt_any_iterator(object).value;
        let mut found = Vec::new();
        while super::super::typy_rt_iterator_advance(iterator, word(0)).value {
            let item = super::super::typy_rt_iterator_item(iterator);
            let object = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(item).unwrap(),
            );
            let text = crate::type_object::typy_rt_object_repr(object);
            found.push(
                (0..crate::string::length(text.value))
                    .map(|index| {
                        char::from_u32(crate::string::code_point(text.value, index)).unwrap()
                    })
                    .collect(),
            );
            typy_rt_decrement(text.value.cast());
        }
        assert!(!super::super::typy_rt_iterator_advance(iterator, word(0)).value);
        typy_rt_decrement(iterator.cast());
        found
    }
}

#[test]
fn typ_25_an_any_value_gives_each_item_as_an_object() {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    let text = crate::string::from_str("ab");
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::list::typy_rt_list_append(list, word(4).cast_unsigned());
        crate::list::typy_rt_list_append(list, word(5).cast_unsigned());
        assert_eq!(items(list.cast()), ["4", "5"]);
        assert_eq!(items(text.cast()), ["'a'", "'b'"]);
        let range = crate::range::object::typy_rt_range_new(word(0), word(2), word(1)).value;
        assert_eq!(items(range.cast()), ["0", "1"]);
        for object in [list.cast(), text.cast(), range.cast::<ObjectHeader>()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_dict_gives_its_keys_and_a_view_of_its_items_gives_pairs() {
    let int = word(ItemKind::Int as i64);
    let dict = crate::dict::typy_rt_dict_new(int, 0, int, 0, word(0));
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::dict::typy_rt_dict_set(dict, word(1).cast_unsigned(), word(10).cast_unsigned());
        assert_eq!(items(dict.cast()), ["1"]);
        let values = crate::dict::typy_rt_dict_view(dict, word(1));
        assert_eq!(items(values.cast()), ["10"]);
        let pairs = crate::dict::typy_rt_dict_view(dict, word(2));
        assert_eq!(items(pairs.cast()), ["(1, 10)"]);
        for object in [values.cast(), pairs.cast(), dict.cast::<ObjectHeader>()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_view_of_items_passes_over_a_removed_entry() {
    let int = word(ItemKind::Int as i64);
    let dict = crate::dict::typy_rt_dict_new(int, 0, int, 0, word(0));
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::dict::typy_rt_dict_set(dict, word(1).cast_unsigned(), word(10).cast_unsigned());
        crate::dict::typy_rt_dict_set(dict, word(2).cast_unsigned(), word(20).cast_unsigned());
        crate::dict::typy_rt_dict_pop(dict, word(1).cast_unsigned());
        let pairs = crate::dict::typy_rt_dict_view(dict, word(2));
        assert_eq!(items(pairs.cast()), ["(2, 20)"]);
        for object in [pairs.cast(), dict.cast::<ObjectHeader>()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_an_iterator_wrapped_again_gives_its_objects_and_a_number_is_refused() {
    let open = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
    let five = crate::boxed::typy_rt_box_float(5.5);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::list::typy_rt_list_append(open, five.expose_provenance() as u64);
        let inner = super::typy_rt_any_iterator(open.cast()).value;
        assert_eq!(items(inner.cast()), ["5.5"]);
        typy_rt_decrement(inner.cast());
        let refused = super::typy_rt_any_iterator(five);
        assert!(crate::exception::classes::derives_from(
            (*refused.exception).class(),
            ExceptionKind::TypeError.class()
        ));
        let shown =
            crate::exception::classes::BASE_EXCEPTION.str.unwrap()(refused.exception.cast());
        let message: String = (0..crate::string::length(shown.value))
            .map(|index| char::from_u32(crate::string::code_point(shown.value, index)).unwrap())
            .collect();
        assert_eq!(message, "'float' object is not iterable");
        typy_rt_decrement(shown.value.cast());
        typy_rt_decrement(refused.exception.cast());
        for object in [open.cast(), five] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_bytearray_gives_its_bytes_and_a_byte_appended_while_it_is_gone_over() {
    let data = crate::bytes::from_slice(b"yo");
    // SAFETY: each object is live, and each is released.
    unsafe {
        let array = crate::bytearray::typy_rt_bytearray_from_bytes(data);
        let iterator = super::typy_rt_any_iterator(array.cast()).value;
        let name = crate::type_object::type_of(iterator.cast()).name();
        assert_eq!(name, "bytearray_iterator");
        let mut found = Vec::new();
        while super::super::typy_rt_iterator_advance(iterator, word(0)).value {
            let item = super::super::typy_rt_iterator_item(iterator);
            let object = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(item).unwrap(),
            );
            found.push(crate::word::inline_value(crate::boxed::typy_rt_unbox_int(
                object,
            )));
            if found.len() == 1 {
                assert!(crate::bytearray::typy_rt_bytearray_append(array, word(33)).is_null());
            }
        }
        assert_eq!(found, [121, 111, 33]);
        typy_rt_decrement(iterator.cast());
        typy_rt_decrement(array.cast());
        typy_rt_decrement(data.cast());
    }
}

#[test]
fn typ_25_an_ended_any_iterator_raises_stop_iteration_when_asked_for_more() {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let iterator = super::typy_rt_any_iterator(list.cast()).value;
        assert!(!super::super::typy_rt_iterator_advance(iterator, word(0)).value);
        let name = crate::type_object::type_of(iterator.cast()).name();
        assert_eq!(name, "iterator");
        let stepped = super::super::typy_rt_iterator_advance(iterator, word(1));
        assert_eq!((*stepped.exception).kind(), ExceptionKind::StopIteration);
        typy_rt_decrement(stepped.exception.cast());
        typy_rt_decrement(iterator.cast());
        typy_rt_decrement(list.cast());
    }
}

#[test]
fn typ_25_an_error_of_the_iterator_an_any_value_gives_comes_back_to_the_caller() {
    let set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::set::typy_rt_set_add(set, word(1).cast_unsigned());
        let iterator = super::typy_rt_any_iterator(set.cast()).value;
        assert!(super::super::typy_rt_iterator_advance(iterator, word(0)).value);
        crate::set::typy_rt_set_add(set, word(2).cast_unsigned());
        let stepped = super::super::typy_rt_iterator_advance(iterator, word(0));
        assert_eq!((*stepped.exception).kind(), ExceptionKind::RuntimeError);
        typy_rt_decrement(stepped.exception.cast());
        typy_rt_decrement(iterator.cast());
        typy_rt_decrement(set.cast());
    }
}

/// Returns each item `reversed(object)` gives through `Any`, as text, or the text of the
/// exception it raises.
fn reversed(object: *mut ObjectHeader) -> Vec<String> {
    // SAFETY: the object is live, and what `reversed` gives is released.
    unsafe {
        let made = super::typy_rt_any_reversed(object);
        if made.exception.is_null() {
            let found = items(made.value);
            typy_rt_decrement(made.value);
            return found;
        }
        let exception = made.exception;
        let text = crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value;
        let shown: String = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        let kind = (*exception).class().name().to_owned();
        typy_rt_decrement(exception.cast());
        vec![format!("{kind}: {shown}")]
    }
}

#[test]
fn typ_25_reversed_reads_each_sequence_an_any_value_holds_from_its_last_item() {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    let tuple = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    let text = crate::string::from_str("ab").cast::<ObjectHeader>();
    let data = crate::bytes::from_slice(b"ab").cast::<ObjectHeader>();
    // SAFETY: each object is live, and each is released.
    unsafe {
        for value in [4, 5] {
            crate::list::typy_rt_list_append(list, word(value).cast_unsigned());
            crate::list::typy_rt_list_append(tuple, word(value).cast_unsigned());
        }
        crate::list::typy_rt_tuple_seal(tuple);
        let array =
            crate::bytearray::typy_rt_bytearray_from_bytes(data.cast()).cast::<ObjectHeader>();
        let range = crate::range::object::typy_rt_range_new(word(0), word(3), word(1))
            .value
            .cast::<ObjectHeader>();
        assert_eq!(reversed(list.cast()), ["5", "4"]);
        assert_eq!(reversed(tuple.cast()), ["5", "4"]);
        assert_eq!(reversed(text), ["'b'", "'a'"]);
        assert_eq!(reversed(data), ["98", "97"]);
        assert_eq!(reversed(array), ["98", "97"]);
        assert_eq!(reversed(range), ["2", "1", "0"]);
        for object in [list.cast(), tuple.cast(), text, data, array, range] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_reversed_reads_a_dict_and_its_views_from_the_last_entry() {
    let int = word(ItemKind::Int as i64);
    let dict = crate::dict::typy_rt_dict_new(int, 0, int, 0, word(0));
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::dict::typy_rt_dict_set(dict, word(1).cast_unsigned(), word(10).cast_unsigned());
        crate::dict::typy_rt_dict_set(dict, word(2).cast_unsigned(), word(20).cast_unsigned());
        assert_eq!(reversed(dict.cast()), ["2", "1"]);
        let keys = crate::dict::typy_rt_dict_view(dict, word(0));
        assert_eq!(reversed(keys.cast()), ["2", "1"]);
        let values = crate::dict::typy_rt_dict_view(dict, word(1));
        assert_eq!(reversed(values.cast()), ["20", "10"]);
        let pairs = crate::dict::typy_rt_dict_view(dict, word(2));
        assert_eq!(reversed(pairs.cast()), ["(2, 20)", "(1, 10)"]);
        for object in [
            keys.cast(),
            values.cast(),
            pairs.cast(),
            dict.cast::<ObjectHeader>(),
        ] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_reversed_refuses_a_value_with_no_order_as_cpython_does() {
    let set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    let number = crate::boxed::typy_rt_box_float(1.5);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::set::typy_rt_set_add(set, word(1).cast_unsigned());
        assert_eq!(
            reversed(set.cast()),
            ["TypeError: 'set' object is not reversible"]
        );
        assert_eq!(
            reversed(number),
            ["TypeError: 'float' object is not reversible"]
        );
        typy_rt_decrement(set.cast());
        typy_rt_decrement(number);
    }
}

#[test]
fn typ_25_next_steps_an_iterator_an_any_value_holds_and_refuses_another_value() {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    // SAFETY: each object is live, and each is released.
    unsafe {
        crate::list::typy_rt_list_append(list, word(7).cast_unsigned());
        let refused = super::typy_rt_any_as_iterator(list.cast());
        assert_eq!((*refused.exception).kind(), ExceptionKind::TypeError);
        typy_rt_decrement(refused.exception.cast());
        let inner = super::typy_rt_any_iterator(list.cast()).value;
        let stepped = super::typy_rt_any_as_iterator(inner.cast()).value;
        assert_eq!(items(stepped.cast()), ["7"]);
        for object in [stepped.cast(), inner.cast(), list.cast::<ObjectHeader>()] {
            typy_rt_decrement(object);
        }
    }
}
