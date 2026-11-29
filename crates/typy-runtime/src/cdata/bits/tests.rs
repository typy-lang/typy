//! Tests of bit fields.

use super::super::tests::{BOOL, INT, class, drop_object, int_of, int_word};
use super::super::{CDataClass, SCALAR, STRUCTURE, ctype, typy_rt_cdata_new};
use super::{typy_rt_cdata_get_bits, typy_rt_cdata_set_bits};
use crate::word::inline;

static UINT: CDataClass = class("c_uint", SCALAR, ctype::UINT32, 4);
static LONG: CDataClass = class("c_long", SCALAR, ctype::INT64, 8);
static ULONG: CDataClass = class("c_ulong", SCALAR, ctype::UINT64, 8);

fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Writes `value` into the bit field of `class` at the integer at `offset`, `shift` and
/// `size`, and returns what the field then reads.
fn written(
    object: *mut super::CDataObject,
    class: &CDataClass,
    (offset, shift, size): (i64, i64, i64),
    value: i64,
) -> i128 {
    // SAFETY: the object is live and the field lies inside it.
    unsafe {
        let value = int_word(i128::from(value));
        typy_rt_cdata_set_bits(object, class, word(offset), word(shift), word(size), value);
        crate::refcount::typy_rt_int_decrement(value);
        int_of(typy_rt_cdata_get_bits(
            object,
            class,
            word(offset),
            word(shift),
            word(size),
        ))
    }
}

#[test]
fn a_bit_field_wraps_to_its_width_and_reads_by_its_sign() {
    let structure = class("Bits", STRUCTURE, 0, 16);
    // SAFETY: the object is made, used and dropped here.
    let object = unsafe { typy_rt_cdata_new(&raw const structure) };
    assert_eq!(written(object, &UINT, (0, 0, 3), 9), 1);
    assert_eq!(written(object, &INT, (0, 3, 4), 8), -8);
    assert_eq!(written(object, &INT, (0, 3, 4), -3), -3);
    assert_eq!(written(object, &INT, (4, 0, 4), 3), 3);
    // The field beside it kept its bits.
    assert_eq!(written(object, &UINT, (0, 0, 3), 5), 5);
    // SAFETY: the object is live.
    let other = int_of(unsafe {
        typy_rt_cdata_get_bits(object, &raw const INT, word(0), word(3), word(4))
    });
    assert_eq!(other, -3);
    assert_eq!(
        written(object, &LONG, (8, 15, 40), (1 << 39) + 1),
        -(1 << 39) + 1
    );
    assert_eq!(written(object, &BOOL, (12, 0, 1), 1), 1);
    drop_object(object);
}

#[test]
fn a_bit_field_of_the_whole_integer_holds_its_every_value() {
    let structure = class("Whole", STRUCTURE, 0, 16);
    // SAFETY: the object is made, used and dropped here.
    let object = unsafe { typy_rt_cdata_new(&raw const structure) };
    assert_eq!(
        written(object, &ULONG, (0, 0, 64), -1),
        i128::from(u64::MAX)
    );
    assert_eq!(written(object, &LONG, (8, 0, 64), -1), -1);
    // A word that is not inline counts as 0 for a place, as no compiled place holds one.
    let huge = int_word(1 << 70);
    // SAFETY: the object is live; the words are the test's own.
    let read = unsafe {
        let read = typy_rt_cdata_get_bits(object, &raw const ULONG, huge, word(0), word(8));
        crate::refcount::typy_rt_int_decrement(huge);
        int_of(read)
    };
    assert_eq!(read, 0xFF);
    drop_object(object);
}
