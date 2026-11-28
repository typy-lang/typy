//! Tests of `Any` values converted to containers of declared item types (TYP-25, ADR-0127).

use crate::header::ObjectHeader;
use crate::list::{ItemKind, ItemType, ListObject, OPEN_ITEMS};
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

/// Returns a list of the item kind `kind` holding `objects`, each converted to the kind, whose
/// references it takes over.
fn list_of(kind: u32, objects: &[*mut ObjectHeader]) -> *mut ListObject {
    let item_type = ItemType::of(kind, core::ptr::null());
    let list = crate::list::new_list(item_type, objects.len());
    for object in objects {
        // SAFETY: each object is live and owned here; the item takes a reference of its own.
        unsafe {
            let item = item_type
                .taken(*object)
                .or_else(|| item_type.sought(*object))
                .unwrap();
            crate::list::typy_rt_list_append_moved(list, item);
            typy_rt_decrement(*object);
        }
    }
    list
}

/// Returns a list of open items holding `objects`.
fn open(objects: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    list_of(OPEN_ITEMS, objects).cast()
}

/// Returns a tuple of open items holding `objects`.
fn tuple(objects: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let list = list_of(OPEN_ITEMS, objects);
    // SAFETY: the list was just made.
    unsafe { crate::list::typy_rt_tuple_seal(list) };
    list.cast()
}

/// Returns a set of the item kind `kind` holding `objects`, whose references it takes over.
fn set_of(kind: u32, objects: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let item_type = ItemType::of(kind, core::ptr::null());
    let set = crate::set::typy_rt_set_new(word(i64::from(kind)), 0);
    for object in objects {
        // SAFETY: each object is live and owned here.
        unsafe {
            let item = item_type.sought(*object).unwrap();
            crate::set::typy_rt_set_add_moved(set, item);
            typy_rt_decrement(*object);
        }
    }
    set.cast()
}

/// Returns a dict of the key and value kinds given, holding `entries`, whose references it
/// takes over.
fn dict_of(
    (key_kind, value_kind): (u32, u32),
    entries: &[(*mut ObjectHeader, *mut ObjectHeader)],
) -> *mut ObjectHeader {
    let (key_type, value_type) = (
        ItemType::of(key_kind, core::ptr::null()),
        ItemType::of(value_kind, core::ptr::null()),
    );
    let dict = crate::dict::typy_rt_dict_new(
        word(i64::from(key_kind)),
        0,
        word(i64::from(value_kind)),
        0,
        word(0),
    );
    for (key, value) in entries {
        // SAFETY: each object is live and owned here.
        unsafe {
            let held = value_type
                .taken(*value)
                .or_else(|| value_type.sought(*value))
                .unwrap();
            crate::dict::typy_rt_dict_set_moved(dict, key_type.sought(*key).unwrap(), held);
            typy_rt_decrement(*key);
            typy_rt_decrement(*value);
        }
    }
    dict.cast()
}

/// Returns the text of a `str`, which it releases.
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

/// Returns what converting `object` to `shape` gave: `same` and `repr` of it when it is the
/// same object, `new` and `repr` of a new one, or the exception's text; releases `object`.
fn converted(object: *mut ObjectHeader, shape: &str, classes: &[*mut ObjectHeader]) -> String {
    let classes = list_of(ItemKind::Object as u32, classes);
    let shape_text = crate::string::from_str(shape);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let result = super::typy_rt_any_to_container(object, shape_text, classes);
        let shown = if result.exception.is_null() {
            let kind = if core::ptr::eq(result.value, object) {
                "same"
            } else {
                "new"
            };
            let text = read(crate::type_object::typy_rt_object_repr(result.value).value);
            typy_rt_decrement(result.value);
            format!("{kind} {text}")
        } else {
            let exception = result.exception;
            let text = read(
                crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value,
            );
            let kind = (*exception).class().name().to_owned();
            typy_rt_decrement(exception.cast());
            format!("{kind}: {text}")
        };
        for held in [object, shape_text.cast(), classes.cast()] {
            typy_rt_decrement(held);
        }
        shown
    }
}

#[test]
fn typ_25_a_list_of_the_declared_item_kind_is_the_same_object() {
    let ints = || list_of(ItemKind::Int as u32, &[int(1), int(2)]).cast();
    assert_eq!(converted(ints(), "Li", &[]), "same [1, 2]");
    assert_eq!(converted(open(&[int(1), int(2)]), "Li", &[]), "new [1, 2]");
    assert_eq!(converted(ints(), "La", &[]), "new [1, 2]");
    assert_eq!(
        converted(open(&[int(1), text("a")]), "La", &[]),
        "same [1, 'a']"
    );
    let words = list_of(ItemKind::Object as u32, &[text("a"), text("b")]);
    assert_eq!(converted(words.cast(), "Ls", &[]), "same ['a', 'b']");
    let data = crate::bytes::from_slice(b"x").cast::<ObjectHeader>();
    let mixed = list_of(ItemKind::Object as u32, &[text("a"), data]);
    assert_eq!(
        converted(mixed.cast(), "Ls", &[]),
        "TypeError: Any holds bytes, not str"
    );
}

#[test]
fn typ_25_each_item_converts_to_its_declared_type_or_raises() {
    let none = crate::boxed::typy_rt_box_none;
    let cases = [
        (
            open(&[crate::boxed::typy_rt_box_float(1.5)]),
            "Lf",
            "new [1.5]",
        ),
        (
            open(&[crate::boxed::typy_rt_box_bool(true)]),
            "Lb",
            "new [True]",
        ),
        (open(&[none()]), "Ln", "new [None]"),
        (
            open(&[crate::bytes::from_slice(b"x").cast()]),
            "Ly",
            "new [b'x']",
        ),
        (open(&[int(1), none()]), "Loi", "new [1, None]"),
        (
            open(&[crate::boxed::typy_rt_box_float(0.5), none()]),
            "Lof",
            "new [0.5, None]",
        ),
        (open(&[none(), text("a")]), "Los", "new [None, 'a']"),
        (
            open(&[crate::boxed::typy_rt_box_bool(true)]),
            "Li",
            "TypeError: Any holds bool, not int",
        ),
        (
            open(&[int(1), text("a")]),
            "Li",
            "TypeError: Any holds str, not int",
        ),
        (
            open(&[text("a"), int(1)]),
            "Los",
            "TypeError: Any holds int, not str | None",
        ),
        (
            open(&[crate::boxed::typy_rt_box_float(0.5)]),
            "Loi",
            "TypeError: Any holds float, not int | None",
        ),
    ];
    for (object, shape, expected) in cases {
        assert_eq!(converted(object, shape, &[]), expected, "{shape}");
    }
}

#[test]
fn typ_25_sets_tuples_and_dicts_convert_by_their_items() {
    let ints = set_of(ItemKind::Int as u32, &[int(1)]);
    assert_eq!(converted(ints, "Si", &[]), "same {1}");
    assert_eq!(
        converted(set_of(OPEN_ITEMS, &[int(2)]), "Si", &[]),
        "new {2}"
    );
    assert_eq!(
        converted(set_of(OPEN_ITEMS, &[text("a")]), "Si", &[]),
        "TypeError: Any holds str, not int"
    );
    assert_eq!(converted(tuple(&[int(1), int(2)]), "Ti", &[]), "new (1, 2)");
    let entries = || [(text("a"), int(1))];
    let typed = dict_of((ItemKind::Object as u32, ItemKind::Int as u32), &entries());
    assert_eq!(converted(typed, "Dsi", &[]), "same {'a': 1}");
    let loose = dict_of((OPEN_ITEMS, OPEN_ITEMS), &entries());
    assert_eq!(converted(loose, "Dsi", &[]), "new {'a': 1}");
    let wrong_value = dict_of((OPEN_ITEMS, OPEN_ITEMS), &[(text("a"), text("x"))]);
    assert_eq!(
        converted(wrong_value, "Dsi", &[]),
        "TypeError: Any holds str, not int"
    );
    let wrong_key = dict_of((OPEN_ITEMS, OPEN_ITEMS), &[(int(1), int(1))]);
    assert_eq!(
        converted(wrong_key, "Dsi", &[]),
        "TypeError: Any holds int, not str"
    );
}

#[test]
fn typ_25_a_nested_container_converts_by_the_same_rule() {
    let inner = || list_of(ItemKind::Int as u32, &[int(1)]).cast::<ObjectHeader>();
    let typed = list_of(ItemKind::Object as u32, &[inner()]);
    assert_eq!(converted(typed.cast(), "LLi", &[]), "same [[1]]");
    let loose = open(&[open(&[int(2)])]);
    assert_eq!(converted(loose, "LLi", &[]), "new [[2]]");
    let half = open(&[inner(), open(&[int(3)])]);
    assert_eq!(converted(half, "LLi", &[]), "new [[1], [3]]");
    assert_eq!(
        converted(open(&[open(&[text("a")])]), "LLi", &[]),
        "TypeError: Any holds str, not int"
    );
    let optional = open(&[crate::boxed::typy_rt_box_none(), open(&[int(4)])]);
    assert_eq!(converted(optional, "LoLi", &[]), "new [None, [4]]");
    assert_eq!(
        converted(open(&[int(5)]), "LoLi", &[]),
        "TypeError: Any holds int, not list[int] | None"
    );
}

#[test]
fn typ_25_an_item_of_a_class_passes_by_its_type_object() {
    let word_type = || {
        let sample = text("x");
        // SAFETY: the object is live; its type object is static.
        let found = unsafe { crate::type_object::type_of(sample) };
        // SAFETY: the sample is owned here.
        unsafe { typy_rt_decrement(sample) };
        core::ptr::from_ref(found).cast_mut().cast::<ObjectHeader>()
    };
    let words = list_of(ItemKind::Object as u32, &[text("a")]);
    assert_eq!(
        converted(words.cast(), "Lc0.", &[word_type()]),
        "same ['a']"
    );
    assert_eq!(
        converted(open(&[int(1)]), "Lc0.", &[word_type()]),
        "TypeError: Any holds int, not str"
    );
}

#[test]
fn typ_25_a_value_of_another_type_names_the_declared_type() {
    let cases = [
        (tuple(&[int(1)]), "Li", "list[int]"),
        (tuple(&[int(1)]), "La", "list[Any]"),
        (open(&[int(1)]), "Si", "set[int]"),
        (open(&[int(1)]), "Tf", "tuple[float, ...]"),
        (open(&[int(1)]), "DsLb", "dict[str, list[bool]]"),
        (open(&[int(1)]), "Doyn", "dict[bytes | None, None]"),
    ];
    for (object, shape, declared) in cases {
        let found = if shape.starts_with('T') || shape.starts_with('S') || shape.starts_with('D') {
            "list"
        } else {
            "tuple"
        };
        assert_eq!(
            converted(object, shape, &[]),
            format!("TypeError: Any holds {found}, not {declared}")
        );
    }
}

#[test]
fn typ_25_a_dict_key_of_a_class_or_a_tuple_of_items_converts_by_its_shape() {
    let word_type = || {
        let sample = text("x");
        // SAFETY: the object is live; its type object is static.
        let found = unsafe { crate::type_object::type_of(sample) };
        // SAFETY: the sample is owned here.
        unsafe { typy_rt_decrement(sample) };
        core::ptr::from_ref(found).cast_mut().cast::<ObjectHeader>()
    };
    let named = dict_of((OPEN_ITEMS, OPEN_ITEMS), &[(text("a"), int(1))]);
    assert_eq!(converted(named, "Dc0.i", &[word_type()]), "new {'a': 1}");
    assert_eq!(
        converted(tuple(&[int(1)]), "Dc0.i", &[word_type()]),
        "TypeError: Any holds tuple, not dict[str, int]"
    );
    let keyed = dict_of(
        (OPEN_ITEMS, OPEN_ITEMS),
        &[(tuple(&[int(1), int(2)]), text("p"))],
    );
    assert_eq!(converted(keyed, "DTis", &[]), "new {(1, 2): 'p'}");
    assert_eq!(
        converted(open(&[int(1)]), "DTis", &[]),
        "TypeError: Any holds list, not dict[tuple[int, ...], str]"
    );
}

#[test]
fn typ_25_a_dict_of_other_kinds_or_keys_and_an_optional_list_take_their_own_paths() {
    let floats = dict_of(
        (ItemKind::Object as u32, ItemKind::Float as u32),
        &[(text("a"), crate::boxed::typy_rt_box_float(1.5))],
    );
    assert_eq!(
        converted(floats, "Dsi", &[]),
        "TypeError: Any holds float, not int"
    );
    let data = crate::bytes::from_slice(b"k").cast::<ObjectHeader>();
    let bytes_keys = dict_of(
        (ItemKind::Object as u32, ItemKind::Int as u32),
        &[(data, int(1))],
    );
    assert_eq!(
        converted(bytes_keys, "Dsi", &[]),
        "TypeError: Any holds bytes, not str"
    );
    // A list of `str | None` holds `None` as null and a `str` as its pointer.
    let optional = list_of(
        ItemKind::OptionalObject as u32,
        &[crate::boxed::typy_rt_box_none()],
    );
    let letter = text("a");
    // SAFETY: the list is live, and takes the reference made for the `str`.
    unsafe {
        crate::list::typy_rt_list_append_moved(optional, letter.expose_provenance() as u64);
    }
    assert_eq!(converted(optional.cast(), "Los", &[]), "same [None, 'a']");
}

/// Returns whether `object` is the container `shape` describes, then releases it.
fn is(object: *mut ObjectHeader, shape: &str) -> bool {
    let classes = list_of(ItemKind::Object as u32, &[]);
    let shape_text = crate::string::from_str(shape);
    // SAFETY: each object is live, and each is released.
    unsafe {
        let found = super::typy_rt_container_is(object, shape_text, classes);
        for held in [object, shape_text.cast(), classes.cast()] {
            typy_rt_decrement(held);
        }
        found
    }
}

#[test]
fn typ_37_a_container_is_its_type_only_when_it_holds_its_items_as_declared() {
    let ints = || list_of(ItemKind::Int as u32, &[int(1), int(2)]).cast();
    assert!(is(ints(), "Li"));
    assert!(!is(ints(), "Lf"));
    assert!(!is(ints(), "Si"));
    assert!(!is(open(&[int(1), int(2)]), "Li"));
    assert!(is(open(&[int(1), text("a")]), "La"));
    assert!(!is(int(3), "Li"));
    assert!(!is(ints(), ""));
    let words = list_of(ItemKind::Object as u32, &[text("a")]);
    assert!(is(words.cast(), "Ls"));
}
