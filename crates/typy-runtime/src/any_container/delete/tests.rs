//! Tests of `del`, slice assignment and `{**mapping}` of values held as `Any`, against
//! CPython 3.15.

use crate::header::ObjectHeader;
use crate::list::{ItemKind, ListObject};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// Returns the `int` word of `value`.
fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns `value` as a boxed `int`.
fn int(value: i64) -> *mut ObjectHeader {
    // SAFETY: the word is inline.
    unsafe { crate::boxed::typy_rt_box_int(word(value)) }
}

/// Returns a list of `int` items.
fn numbers(values: &[i64]) -> *mut ListObject {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    for value in values {
        // SAFETY: the list is live, and the item is an inline `int`.
        unsafe { crate::list::typy_rt_list_append(list, word(*value).cast_unsigned()) };
    }
    list
}

/// Returns the items of a list of `int` items.
fn items(list: *mut ListObject) -> Vec<i64> {
    // SAFETY: the list is live, and each index is below its length.
    unsafe {
        (0..(*list).length)
            .map(|index| crate::word::inline_value((*list).item(index).cast_signed()))
            .collect()
    }
}

/// Returns `repr` of an object, or the text of an exception, each released.
fn shown(object: *mut ObjectHeader) -> String {
    // SAFETY: the object is live and owned here.
    unsafe {
        let text = crate::type_object::typy_rt_object_repr(object).value;
        let found = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        typy_rt_decrement(object);
        found
    }
}

/// Returns a slice of the bounds, each `None` when missing.
fn slice(bounds: [Option<i64>; 3]) -> *mut ObjectHeader {
    let [first, last, stride] = bounds.map(|bound| bound.map_or(0, word));
    // SAFETY: each word is inline or 0.
    unsafe { crate::slice::object::typy_rt_slice_new(first, last, stride).cast() }
}

#[test]
fn typ_25_del_removes_a_list_item_or_slice() {
    let list = numbers(&[1, 2, 3, 4, 5]);
    let (index, range) = (int(-1), slice([Some(0), None, Some(2)]));
    // SAFETY: each object is live.
    unsafe {
        assert!(
            super::typy_rt_any_delete_item(list.cast(), index)
                .exception
                .is_null()
        );
        assert_eq!(items(list), [1, 2, 3, 4]);
        assert!(
            super::typy_rt_any_delete_item(list.cast(), range)
                .exception
                .is_null()
        );
        assert_eq!(items(list), [2, 4]);
        let far = int(9);
        let raised = super::typy_rt_any_delete_item(list.cast(), far);
        assert_eq!(
            shown(raised.exception.cast()),
            "IndexError('list assignment index out of range')"
        );
        for object in [list.cast(), index, range, far] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_del_removes_a_dict_entry_and_refuses_text() {
    let kind = word(ItemKind::Int as i64);
    let dict = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
    let (one, two) = (int(1), int(2));
    let text = crate::string::from_str("ab");
    // SAFETY: each object is live.
    unsafe {
        crate::dict::typy_rt_dict_set(dict, word(1).cast_unsigned(), word(10).cast_unsigned());
        assert!(
            super::typy_rt_any_delete_item(dict.cast(), one)
                .exception
                .is_null()
        );
        assert_eq!((*dict).used, 0);
        let missing = super::typy_rt_any_delete_item(dict.cast(), two);
        assert_eq!(shown(missing.exception.cast()), "KeyError(2)");
        let refused = super::typy_rt_any_delete_item(text.cast(), one);
        assert_eq!(
            shown(refused.exception.cast()),
            "TypeError(\"'str' object doesn't support item deletion\")"
        );
        for object in [dict.cast(), one, two, text.cast()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_slice_of_a_list_takes_the_items_of_an_iterable() {
    let (list, source) = (numbers(&[1, 2, 3]), numbers(&[7, 8, 9]));
    let range = slice([Some(1), Some(2), None]);
    // SAFETY: each object is live.
    unsafe {
        let set = crate::any_container::typy_rt_any_set_item(list.cast(), range, source.cast());
        assert!(set.exception.is_null());
        assert_eq!(items(list), [1, 7, 8, 9, 3]);
        let text = crate::string::from_str("x");
        let refused = crate::any_container::typy_rt_any_set_item(list.cast(), range, text.cast());
        assert!(!refused.exception.is_null());
        typy_rt_decrement(refused.exception.cast());
        for object in [list.cast(), source.cast(), range, text.cast()] {
            typy_rt_decrement(object);
        }
    }
}

#[test]
fn typ_25_a_mapping_merges_into_a_dict_display() {
    let open = word(i64::from(crate::list::OPEN_ITEMS));
    let target = crate::dict::typy_rt_dict_new(open, 0, open, 0, word(0));
    let kind = word(ItemKind::Int as i64);
    let source = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
    let three = int(3);
    // SAFETY: each object is live.
    unsafe {
        crate::dict::typy_rt_dict_set(source, word(1).cast_unsigned(), word(2).cast_unsigned());
        let merged = super::typy_rt_any_merge(target.cast(), source.cast());
        assert_eq!(shown(merged.value), "{1: 2}");
        let refused = super::typy_rt_any_merge(target.cast(), three);
        assert_eq!(
            shown(refused.exception.cast()),
            "TypeError(\"'int' object is not a mapping\")"
        );
        for object in [target.cast(), source.cast(), three] {
            typy_rt_decrement(object);
        }
    }
}
