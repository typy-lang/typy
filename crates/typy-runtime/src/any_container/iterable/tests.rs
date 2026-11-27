//! Tests of `sum` and `dict` of the iterables `Any` values hold, against CPython 3.15.

use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;
use crate::{ExceptionObject, Raising};

/// Returns `value` as a boxed `int`.
fn int(value: i128) -> *mut ObjectHeader {
    let word = crate::int::value::Integer::from_i128(value).into_word();
    // SAFETY: the word is this function's own, and released once boxed.
    unsafe {
        let boxed = crate::boxed::typy_rt_box_int(word);
        crate::refcount::typy_rt_int_decrement(word);
        boxed
    }
}

/// Returns `int(digits)` as a boxed `int`, for one too large for an `i128`.
fn parsed(digits: &str) -> *mut ObjectHeader {
    let text = crate::string::from_str(digits);
    // SAFETY: the text is live and released; the word is released once boxed.
    unsafe {
        let word = crate::int::typy_rt_int_from_str(text, inline(10).unwrap()).value;
        typy_rt_decrement(text.cast());
        let boxed = crate::boxed::typy_rt_box_int(word);
        crate::refcount::typy_rt_int_decrement(word);
        boxed
    }
}

/// Returns `value` as a boxed `float`.
fn float(value: f64) -> *mut ObjectHeader {
    crate::boxed::typy_rt_box_float(value)
}

/// Returns a list of open items holding `items`, whose references it takes.
fn list(items: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let made = crate::list::new_list(ItemType::of(OPEN_ITEMS, core::ptr::null()), items.len());
    // SAFETY: each item is live, and the list takes the caller's reference to it.
    unsafe {
        for item in items {
            crate::list::push_retained(made, item.expose_provenance() as u64);
            typy_rt_decrement(*item);
        }
    }
    made.cast()
}

/// Returns a tuple of open items holding `items`, whose references it takes.
fn tuple(items: &[*mut ObjectHeader]) -> *mut ObjectHeader {
    let made = list(items);
    // SAFETY: the list is new, and sealed before anything reads it.
    unsafe { crate::list::typy_rt_tuple_seal(made.cast::<ListObject>()) };
    made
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

/// Returns `repr` of what a call gave, or the exception's kind and text, and releases it.
fn shown(result: Raising<*mut ObjectHeader>) -> String {
    // SAFETY: the result is live and owned here.
    unsafe {
        if result.exception.is_null() {
            let text = read(crate::type_object::typy_rt_object_repr(result.value).value);
            typy_rt_decrement(result.value);
            return text;
        }
        let exception: *mut ExceptionObject = result.exception;
        let text =
            read(crate::exception::classes::BASE_EXCEPTION.str.unwrap()(exception.cast()).value);
        let kind = (*exception).class().name().to_owned();
        typy_rt_decrement(exception.cast());
        format!("{kind}: {text}")
    }
}

/// Returns what `sum(iterable, start)` gave, and releases both.
fn summed(iterable: *mut ObjectHeader, start: *mut ObjectHeader) -> String {
    // SAFETY: both are live and owned here.
    unsafe {
        let text = shown(super::typy_rt_any_sum(
            iterable,
            start,
            crate::boxed::typy_rt_box_none(),
        ));
        typy_rt_decrement(iterable);
        typy_rt_decrement(start);
        text
    }
}

#[test]
fn typ_25_sum_adds_numbers_with_the_rounding_of_cpython_3_14() {
    let truth = crate::boxed::typy_rt_box_bool(true);
    let cases = [
        (list(&[int(1), int(2), truth]), int(0), "4"),
        (
            list(&[float(0.1), int(1), float(0.1), int(1), float(0.1)]),
            int(0),
            "2.3",
        ),
        // The `int` an item holds is compensated once the total is a `float`.
        (list(&[float(1e100), int(1), float(-1e100)]), int(0), "1.0"),
        // A total past a C `long` is added as objects, without compensation.
        (
            list(&[int(1 << 62), int(1 << 62), float(1.5)]),
            int(0),
            "9.223372036854776e+18",
        ),
        (
            list(&[int(1 << 64), float(1.5), int(-(1 << 64))]),
            int(0),
            "0.0",
        ),
        (list(&[float(-0.0)]), int(0), "0.0"),
        (list(&[]), float(-0.0), "-0.0"),
        (list(&[float(-0.0)]), float(-0.0), "-0.0"),
        (
            list(&[float(f64::INFINITY), float(1.0), float(-1e308)]),
            int(0),
            "inf",
        ),
        (list(&[int(1), int(2)]), float(0.5), "3.5"),
        (
            list(&[int(1), int(2)]),
            crate::boxed::typy_rt_box_bool(true),
            "4",
        ),
        (
            list(&[float(0.5), float(0.25)]),
            int(1 << 64),
            "1.8446744073709552e+19",
        ),
        (
            list(&[list(&[int(1)]), list(&[int(2)])]),
            list(&[]),
            "[1, 2]",
        ),
        (
            list(&[tuple(&[int(1)]), tuple(&[int(2)])]),
            tuple(&[]),
            "(1, 2)",
        ),
    ];
    for (iterable, start, expected) in cases {
        assert_eq!(summed(iterable, start), expected);
    }
}

#[test]
fn typ_25_sum_raises_the_errors_of_cpython_3_15() {
    let huge = || parsed(&format!("1{}", "0".repeat(400)));
    let cases = [
        (
            list(&[int(1), crate::string::from_str("a").cast()]),
            int(0),
            "TypeError: unsupported operand type(s) for +: 'int' and 'str'",
        ),
        (
            list(&[float(0.5), crate::string::from_str("a").cast()]),
            int(0),
            "TypeError: unsupported operand type(s) for +: 'float' and 'str'",
        ),
        (
            list(&[float(0.5), huge()]),
            int(0),
            "OverflowError: int too large to convert to float",
        ),
        (
            list(&[int(1 << 64), float(0.5), huge()]),
            int(0),
            "OverflowError: int too large to convert to float",
        ),
        (
            list(&[huge(), float(0.5)]),
            int(0),
            "OverflowError: int too large to convert to float",
        ),
        (
            list(&[]),
            crate::string::from_str("").cast(),
            "TypeError: sum() can't sum strings [use ''.join(seq) instead]",
        ),
        (
            list(&[]),
            crate::bytes::from_slice(b"").cast(),
            "TypeError: sum() can't sum bytes [use b''.join(seq) instead]",
        ),
        (
            int(5),
            crate::string::from_str("").cast(),
            "TypeError: 'int' object is not iterable",
        ),
    ];
    for (iterable, start, expected) in cases {
        assert_eq!(summed(iterable, start), expected);
    }
    let data = crate::bytes::from_slice(b"");
    // SAFETY: the bytes are live and released.
    let array = unsafe {
        let array = crate::bytearray::typy_rt_bytearray_from_bytes(data.cast());
        typy_rt_decrement(data.cast());
        array
    };
    assert_eq!(
        summed(list(&[]), array.cast()),
        "TypeError: sum() can't sum bytearray [use b''.join(seq) instead]"
    );
}

#[test]
fn typ_25_dict_takes_pairs_as_dict_update_takes_them() {
    let letter = || crate::string::from_str("a").cast::<ObjectHeader>();
    let cases = [
        (list(&[tuple(&[int(1), letter()])]), "{1: 'a'}"),
        (list(&[list(&[int(2), letter()])]), "{2: 'a'}"),
        (list(&[int(1)]), "TypeError: object is not iterable"),
        (int(5), "TypeError: 'int' object is not iterable"),
    ];
    for (iterable, expected) in cases {
        // SAFETY: the iterable is live and released.
        unsafe {
            assert_eq!(shown(super::typy_rt_any_dict(iterable)), expected);
            typy_rt_decrement(iterable);
        }
    }
}

/// The boxed entry of an adder that gives the number of its positional arguments, boxed.
unsafe extern "C" fn counted(
    _function: *mut ObjectHeader,
    arguments: *mut ListObject,
    _keywords: *mut crate::dict::DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the call passes a live list, and a small word is inline.
    unsafe {
        Raising::ok(crate::boxed::typy_rt_box_int(crate::word::small(
            (*arguments).length,
        )))
    }
}

/// A function object as the compiler lays one out: its header, then its descriptor.
#[repr(C)]
struct Function {
    header: ObjectHeader,
    descriptor: *const crate::function::FunctionDescriptor,
}

#[test]
fn typ_25_sum_adds_an_instance_through_the_programs_adder() {
    use crate::function::FunctionDescriptor;
    let descriptor = |code: *const core::ffi::c_void| FunctionDescriptor {
        name: crate::string::from_str("<adder>"),
        qualified_name: crate::string::from_str("<adder>"),
        code,
        captures: core::ptr::null(),
        identity: core::ptr::null(),
        boxed: core::ptr::null(),
    };
    let entry = descriptor(counted as *const core::ffi::c_void);
    let mut own = descriptor(core::ptr::null());
    own.boxed = &raw const entry;
    let adder = Box::leak(Box::new(Function {
        header: ObjectHeader {
            reference_count: crate::header::IMMORTAL,
            type_id: crate::header::FUNCTION_TYPE_ID,
        },
        descriptor: &raw const own,
    }));
    // An instance of a class, which only the adder reads; it is never released.
    let instance = Box::leak(Box::new(ObjectHeader {
        reference_count: crate::header::IMMORTAL,
        type_id: crate::header::INSTANCE_TYPE_ID,
    }));
    let adder: *mut ObjectHeader = core::ptr::from_mut(adder).cast();
    let instance: *mut ObjectHeader = core::ptr::from_mut(instance);
    let total = |items: &[*mut ObjectHeader]| {
        let iterable = list(items);
        let start = int(0);
        // SAFETY: each is live, and the iterable and the start are released.
        unsafe {
            let text = shown(super::typy_rt_any_sum(iterable, start, adder));
            typy_rt_decrement(iterable);
            typy_rt_decrement(start);
            text
        }
    };
    // The adder gives 2 for `0 + instance`, then `2 + 1` adds as integers.
    assert_eq!(total(&[instance, int(1)]), "3");
    assert_eq!(
        total(&[crate::string::from_str("a").cast()]),
        "TypeError: unsupported operand type(s) for +: 'int' and 'str'"
    );
    // A start that is an instance takes the first item through the adder too.
    let iterable = list(&[int(1)]);
    // SAFETY: each is live, and the iterable is released; the instance is never released.
    unsafe {
        assert_eq!(
            shown(super::typy_rt_any_sum(iterable, instance, adder)),
            "2"
        );
        typy_rt_decrement(iterable);
    }
}

/// Returns an iterator over a set that grew after its first step, so its next step raises
/// CPython's `RuntimeError`.
fn changed_iterator() -> *mut ObjectHeader {
    let set = crate::set::typy_rt_set_new(inline(crate::list::ItemKind::Int as i64).unwrap(), 0);
    // SAFETY: the set is live; the iterator keeps a reference of its own to it.
    unsafe {
        crate::set::typy_rt_set_add(set, inline(1).unwrap().cast_unsigned());
        let iterator =
            crate::iterator::typy_rt_iterable_iterator(set.cast(), core::ptr::null()).value;
        assert!(crate::iterator::typy_rt_iterator_advance(iterator, inline(0).unwrap()).value);
        crate::set::typy_rt_set_add(set, inline(2).unwrap().cast_unsigned());
        typy_rt_decrement(set.cast());
        iterator.cast()
    }
}

#[test]
fn typ_25_sum_and_dict_raise_what_going_over_the_iterable_raises() {
    let changed = "RuntimeError: Set changed size during iteration";
    assert_eq!(summed(changed_iterator(), int(0)), changed);
    assert_eq!(summed(changed_iterator(), list(&[])), changed);
    let iterator = changed_iterator();
    // SAFETY: the iterator is live and released.
    unsafe {
        assert_eq!(shown(super::typy_rt_any_dict(iterator)), changed);
        typy_rt_decrement(iterator);
    }
}
