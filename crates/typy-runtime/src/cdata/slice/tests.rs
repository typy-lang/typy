//! Tests of slices of `ctypes` arrays and pointers.

use super::super::made::{PROGRAM_MODULE, array_class};
use super::super::tests::{
    ADDRESS, BOOL, CHAR, DOUBLE, INT, TEXT, WIDE, bytes_of, classes, drop_object, message, text,
};
use super::super::{
    CDataObject, typy_rt_cdata_item, typy_rt_cdata_new, typy_rt_cdata_set_address,
    typy_rt_cdata_set_bool, typy_rt_cdata_set_bytes, typy_rt_cdata_set_float,
    typy_rt_cdata_set_int,
};
use super::{typy_rt_cdata_slice, typy_rt_cdata_slice_bytes, typy_rt_cdata_slice_str};
use crate::header::ObjectHeader;
use crate::list::ListObject;
use crate::slice::{START, STEP, STOP};
use crate::word::inline;

const NONE: i64 = 0;

fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns the slice of `object` by the bounds given, as a list or the error's text.
fn sliced(object: *mut CDataObject, bounds: [Option<i64>; 3]) -> Result<*mut ListObject, String> {
    let present = [START, STOP, STEP]
        .iter()
        .zip(bounds)
        .filter(|(_, bound)| bound.is_some())
        .fold(0, |bits, (bit, _)| bits | bit);
    let [first, last, stride] = bounds.map(|bound| bound.map_or(NONE, word));
    // SAFETY: the object is live and the bounds are words.
    let result = unsafe { typy_rt_cdata_slice(object, first, last, stride, word(present)) };
    if result.exception.is_null() {
        Ok(result.value.cast())
    } else {
        Err(message(result.exception))
    }
}

/// Returns the items of a list of `int` words, which it releases.
fn ints(list: *mut ListObject) -> Vec<i128> {
    // SAFETY: the list is live and holds `int` words; it is dropped here.
    unsafe {
        let items = (0..(*list).length)
            .map(|index| {
                let item = (*list).item(index).cast_signed();
                crate::int::value::Integer::from_word(item)
                    .to_i128()
                    .unwrap()
            })
            .collect();
        crate::refcount::typy_rt_decrement(list.cast());
        items
    }
}

/// Returns a new array of `values` as `c_int`.
fn int_array(values: &[i64]) -> *mut CDataObject {
    let length = i64::try_from(values.len()).unwrap();
    let class = array_class(&INT, word(length), PROGRAM_MODULE).unwrap();
    // SAFETY: each item is inside the new array.
    unsafe {
        let array = typy_rt_cdata_new(class);
        for (index, value) in values.iter().enumerate() {
            let item = typy_rt_cdata_item(array, word(i64::try_from(index).unwrap())).value;
            typy_rt_cdata_set_int(item, word(*value));
            drop_object(item);
        }
        array
    }
}

#[test]
fn a_slice_of_an_array_selects_as_a_list_slice_does() {
    let array = int_array(&[1, 2, 3, 4]);
    assert_eq!(
        ints(sliced(array, [Some(0), Some(2), None]).unwrap()),
        [1, 2]
    );
    assert_eq!(
        ints(sliced(array, [None, None, Some(-1)]).unwrap()),
        [4, 3, 2, 1]
    );
    assert_eq!(
        ints(sliced(array, [Some(-3), None, None]).unwrap()),
        [2, 3, 4]
    );
    assert_eq!(
        ints(sliced(array, [Some(5), Some(9), None]).unwrap()),
        Vec::<i128>::new()
    );
    assert_eq!(
        sliced(array, [None, None, Some(0)]).unwrap_err(),
        "slice step cannot be zero"
    );
    drop_object(array);
}

#[test]
fn a_slice_through_a_pointer_needs_its_stop_and_counts_from_the_address() {
    let classes = classes();
    let array = int_array(&[1, 2, 3, 4]);
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let pointer = super::super::typy_rt_cdata_pointer(&raw const classes.pointer, array);
        assert_eq!(
            ints(sliced(pointer, [None, Some(2), None]).unwrap()),
            [1, 2]
        );
        assert_eq!(
            ints(sliced(pointer, [Some(3), Some(0), Some(-1)]).unwrap()),
            [4, 3, 2]
        );
        assert_eq!(
            ints(sliced(pointer, [Some(1), Some(1), None]).unwrap()),
            Vec::<i128>::new()
        );
        assert_eq!(
            ints(sliced(pointer, [Some(0), Some(2), Some(-1)]).unwrap()),
            Vec::<i128>::new()
        );
        for (bounds, error) in [
            ([Some(1), None, None], "slice stop is required"),
            (
                [None, Some(0), Some(-1)],
                "slice start is required for step < 0",
            ),
            ([Some(0), Some(2), Some(0)], "slice step cannot be zero"),
        ] {
            assert_eq!(sliced(pointer, bounds).unwrap_err(), error);
        }
        drop_object(pointer);
        let null = typy_rt_cdata_new(&raw const classes.pointer);
        assert_eq!(
            sliced(null, [None, Some(2), None]).unwrap_err(),
            "NULL pointer access"
        );
        assert_eq!(
            ints(sliced(null, [Some(1), Some(1), None]).unwrap()),
            Vec::<i128>::new()
        );
        drop_object(null);
    }
    drop_object(array);
}

#[test]
fn a_slice_of_characters_is_bytes_or_a_str() {
    let chars = array_class(&CHAR, word(5), PROGRAM_MODULE).unwrap();
    let wides = array_class(&WIDE, word(3), PROGRAM_MODULE).unwrap();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(chars);
        let hello = crate::bytes::from_slice(b"hello");
        assert!(super::super::text::typy_rt_cdata_set_chars_raw(array, hello).is_null());
        crate::refcount::typy_rt_decrement(hello.cast());
        let present = word(START | STOP);
        let slice = typy_rt_cdata_slice_bytes(array, word(1), word(4), NONE, present);
        assert_eq!(bytes_of(slice.value.cast()), b"ell");
        drop_object(array);
        let array = typy_rt_cdata_new(wides);
        let letters = crate::string::from_str("abc");
        assert!(super::super::text::typy_rt_cdata_set_wide_chars_value(array, letters).is_null());
        crate::refcount::typy_rt_decrement(letters.cast());
        let slice = typy_rt_cdata_slice_str(array, word(0), word(2), NONE, present);
        assert_eq!(text(slice.value.cast()), "ab");
        drop_object(array);
    }
}

#[test]
fn a_slice_of_other_items_holds_their_values_or_objects_over_them() {
    let doubles = array_class(&DOUBLE, word(2), PROGRAM_MODULE).unwrap();
    let flags = array_class(&BOOL, word(2), PROGRAM_MODULE).unwrap();
    let texts = array_class(&TEXT, word(2), PROGRAM_MODULE).unwrap();
    let addresses = array_class(&ADDRESS, word(2), PROGRAM_MODULE).unwrap();
    let rows = array_class(
        array_class(&INT, word(2), PROGRAM_MODULE).unwrap(),
        word(2),
        PROGRAM_MODULE,
    )
    .unwrap();
    let all = [None, None, None];
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(doubles);
        let second = typy_rt_cdata_item(array, word(1)).value;
        typy_rt_cdata_set_float(second, 2.5);
        drop_object(second);
        let list = sliced(array, all).unwrap();
        assert_eq!(f64::from_bits((*list).item(1)), 2.5);
        crate::refcount::typy_rt_decrement(list.cast());
        drop_object(array);
        let array = typy_rt_cdata_new(flags);
        let first = typy_rt_cdata_item(array, word(0)).value;
        typy_rt_cdata_set_bool(first, true);
        drop_object(first);
        let list = sliced(array, all).unwrap();
        assert_eq!(((*list).item(0), (*list).item(1)), (1, 0));
        crate::refcount::typy_rt_decrement(list.cast());
        drop_object(array);
        let array = typy_rt_cdata_new(texts);
        let first = typy_rt_cdata_item(array, word(0)).value;
        let kept = crate::bytes::from_slice(b"x");
        typy_rt_cdata_set_bytes(first, kept);
        crate::refcount::typy_rt_decrement(kept.cast());
        drop_object(first);
        let list = sliced(array, all).unwrap();
        let read: *mut crate::string::StrObject =
            core::ptr::with_exposed_provenance_mut(usize::try_from((*list).item(0)).unwrap());
        crate::refcount::typy_rt_increment(read.cast());
        assert_eq!(bytes_of(read), b"x");
        assert_eq!((*list).item(1), 0);
        crate::refcount::typy_rt_decrement(list.cast());
        drop_object(array);
        let array = typy_rt_cdata_new(addresses);
        let first = typy_rt_cdata_item(array, word(0)).value;
        typy_rt_cdata_set_address(first, word(16));
        drop_object(first);
        assert_eq!(ints(sliced(array, [Some(0), Some(1), None]).unwrap()), [16]);
        drop_object(array);
        let array = typy_rt_cdata_new(rows);
        let list = sliced(array, all).unwrap();
        let row: *mut ObjectHeader =
            core::ptr::with_exposed_provenance_mut(usize::try_from((*list).item(1)).unwrap());
        assert_eq!(
            super::super::class_of(row.cast()).type_object.name(),
            "c_int_Array_2"
        );
        crate::refcount::typy_rt_decrement(list.cast());
        drop_object(array);
    }
}
