//! Tests of the methods of the built-in collections an `Any` value holds, against CPython
//! 3.15's results and errors (TYP-25, ADR-0126).

mod collections;
mod lists;
mod tuples;

use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::ObjectHeader;
use crate::list::{ItemKind, ListObject, OPEN_ITEMS};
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

/// Returns a `str` object of `text`.
fn text(text: &str) -> *mut ObjectHeader {
    crate::string::from_str(text).cast()
}

/// Returns the text of a `str` object, which it releases.
fn read(text: *mut crate::string::StrObject) -> String {
    // SAFETY: the string is live and owned here.
    unsafe {
        let found = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        found
    }
}

/// Returns `repr(object)`.
fn shown(object: *mut ObjectHeader) -> String {
    // SAFETY: the object is live.
    read(unsafe { crate::type_object::typy_rt_object_repr(object) }.value)
}

/// Returns a list of `int` items.
fn ints(values: &[i64]) -> *mut ObjectHeader {
    let list = crate::list::typy_rt_list_new(word(ItemKind::Int as i64), word(0), 0);
    for value in values {
        // SAFETY: the list is live, and the item is an inline `int`.
        unsafe { crate::list::typy_rt_list_append(list, word(*value).cast_unsigned()) };
    }
    list.cast()
}

/// Returns a dict of `int` keys and values.
fn int_dict(entries: &[(i64, i64)]) -> *mut ObjectHeader {
    let kind = word(ItemKind::Int as i64);
    let dict = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, word(0));
    for (key, value) in entries {
        // SAFETY: the dict is live, and the items are inline `int` words.
        unsafe {
            crate::dict::typy_rt_dict_set(
                dict,
                word(*key).cast_unsigned(),
                word(*value).cast_unsigned(),
            );
        }
    }
    dict.cast()
}

/// Returns a set of `int` items.
fn int_set(values: &[i64]) -> *mut ObjectHeader {
    let set = crate::set::typy_rt_set_new(word(ItemKind::Int as i64), 0);
    for value in values {
        // SAFETY: the set is live, and the item is an inline `int`.
        unsafe { crate::set::typy_rt_set_add(set, word(*value).cast_unsigned()) };
    }
    set.cast()
}

/// Returns a list of open items holding `objects`, whose references it takes over.
fn objects(objects: &[*mut ObjectHeader]) -> *mut ListObject {
    let list = crate::list::typy_rt_list_new(word(i64::from(OPEN_ITEMS)), word(0), 0);
    for object in objects {
        // SAFETY: each object is live and owned here.
        unsafe { crate::list::typy_rt_list_append_moved(list, object.expose_provenance() as u64) };
    }
    list
}

/// Returns a dict of `str` keys and open values from `entries`, whose values it takes over.
fn keywords(entries: &[(&str, *mut ObjectHeader)]) -> *mut crate::dict::DictObject {
    let kind = word(ItemKind::Object as i64);
    let dict = crate::dict::typy_rt_dict_new(kind, 0, word(i64::from(OPEN_ITEMS)), 0, word(0));
    for (name, value) in entries {
        let key = text(name);
        // SAFETY: the dict takes references of its own; these are released after.
        unsafe {
            crate::dict::typy_rt_dict_set(
                dict,
                key.expose_provenance() as u64,
                value.expose_provenance() as u64,
            );
            typy_rt_decrement(key);
            typy_rt_decrement(*value);
        }
    }
    dict
}

/// Calls `receiver.name(*arguments, **named)`, releasing the arguments.
fn call(
    receiver: *mut ObjectHeader,
    name: &str,
    arguments: &[*mut ObjectHeader],
    named: &[(&str, *mut ObjectHeader)],
) -> Raising<*mut ObjectHeader> {
    let method = crate::string::from_str(name);
    let (given, keywords) = (objects(arguments), keywords(named));
    // SAFETY: each object is live, and each is released.
    unsafe {
        let result = super::typy_rt_any_method(method, receiver, given, keywords);
        for object in [method.cast(), given.cast(), keywords.cast::<ObjectHeader>()] {
            typy_rt_decrement(object);
        }
        result
    }
}

/// Returns the text of what a call gave: `repr` of its result, or the exception's class name
/// and text.
fn outcome(result: Raising<*mut ObjectHeader>) -> String {
    if result.exception.is_null() {
        let text = shown(result.value);
        // SAFETY: the result is owned here.
        unsafe { typy_rt_decrement(result.value) };
        return text;
    }
    raised(result.exception)
}

/// Returns an exception as `Kind: text`, and releases it.
fn raised(exception: *mut ExceptionObject) -> String {
    // SAFETY: the exception is live and owned here.
    unsafe {
        let kind = match (*exception).kind() {
            ExceptionKind::TypeError => "TypeError",
            ExceptionKind::ValueError => "ValueError",
            ExceptionKind::KeyError => "KeyError",
            ExceptionKind::IndexError => "IndexError",
            ExceptionKind::AttributeError => "AttributeError",
            ExceptionKind::RuntimeError => "RuntimeError",
            _ => "other",
        };
        let text =
            read(crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value);
        typy_rt_decrement(exception.cast());
        format!("{kind}: {text}")
    }
}

/// Calls `receiver.name(*arguments)` and returns what it gave, as `outcome` writes it.
fn says(receiver: *mut ObjectHeader, name: &str, arguments: &[*mut ObjectHeader]) -> String {
    outcome(call(receiver, name, arguments, &[]))
}

/// Releases each object.
fn release(objects: &[*mut ObjectHeader]) {
    for object in objects {
        // SAFETY: each object is live and owned here.
        unsafe { typy_rt_decrement(*object) };
    }
}

#[test]
fn typ_25_a_method_no_collection_has_raises_attribute_error_before_its_arguments() {
    let list = ints(&[1]);
    let word_text = text("ab");
    let keys = crate::string::from_str("keys");
    let append = crate::string::from_str("append");
    // SAFETY: each object is live, and each is released.
    unsafe {
        assert!(super::typy_rt_any_method_found(append, list).is_null());
        for receiver in [list, word_text] {
            let found = super::typy_rt_any_method_found(keys, receiver);
            assert!(raised(found).starts_with("AttributeError: '"));
        }
        typy_rt_decrement(keys.cast());
        typy_rt_decrement(append.cast());
    }
    assert_eq!(
        says(list, "keys", &[]),
        "AttributeError: 'list' object has no attribute 'keys'"
    );
    release(&[list, word_text]);
}

#[test]
fn typ_25_a_method_given_other_arguments_raises_cpython_s_type_error() {
    let list = ints(&[1]);
    let dict = int_dict(&[]);
    let set = int_set(&[]);
    let cases: [(*mut ObjectHeader, &str, Vec<*mut ObjectHeader>, &str); 7] = [
        (
            list,
            "append",
            vec![],
            "list.append() takes exactly one argument (0 given)",
        ),
        (
            list,
            "clear",
            vec![int(1)],
            "list.clear() takes no arguments (1 given)",
        ),
        (
            list,
            "insert",
            vec![int(1)],
            "insert expected 2 arguments, got 1",
        ),
        (
            list,
            "pop",
            vec![int(1), int(2)],
            "pop expected at most 1 argument, got 2",
        ),
        (
            list,
            "index",
            vec![],
            "index expected at least 1 argument, got 0",
        ),
        (
            dict,
            "get",
            vec![int(1), int(2), int(3)],
            "get expected at most 2 arguments, got 3",
        ),
        (
            list,
            "sort",
            vec![int(1)],
            "sort() takes no positional arguments",
        ),
    ];
    for (receiver, name, arguments, message) in cases {
        assert_eq!(
            says(receiver, name, &arguments),
            format!("TypeError: {message}")
        );
    }
    let named = [
        (
            list,
            "sort",
            "sort() got an unexpected keyword argument 'z'",
        ),
        (list, "append", "list.append() takes no keyword arguments"),
        (set, "union", "set.union() takes no keyword arguments"),
        (dict, "get", "dict.get() takes no keyword arguments"),
    ];
    for (receiver, name, message) in named {
        let arguments = if name == "append" {
            vec![int(1)]
        } else {
            vec![]
        };
        let result = call(receiver, name, &arguments, &[("z", int(1))]);
        assert_eq!(outcome(result), format!("TypeError: {message}"));
    }
    release(&[list, dict, set]);
}
