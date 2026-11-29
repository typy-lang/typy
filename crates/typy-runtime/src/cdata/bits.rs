//! Bit fields of `ctypes` structures and unions: the bits of an integer of the field's class,
//! read signed or unsigned as its type is, and written wrapped to their width (FFI-11).

use super::{CDataClass, CDataObject, ctype};
use crate::word::{inline_value, is_inline};

/// Returns the value of an `int` word that is inline, or 0.
fn small(word: i64) -> i64 {
    if is_inline(word) {
        inline_value(word)
    } else {
        0
    }
}

/// Returns whether integers of `class` are signed.
const fn signed(class: &CDataClass) -> bool {
    matches!(
        class.ctype,
        ctype::INT8 | ctype::INT16 | ctype::INT32 | ctype::INT64
    )
}

/// Returns the mask of the `size` lowest bits.
const fn mask(size: u32) -> u64 {
    if size >= 64 {
        u64::MAX
    } else {
        (1 << size) - 1
    }
}

/// Returns where the integer that holds a bit field lies, and how many bytes it has.
///
/// # Safety
///
/// `object` is a live structure, `class` the field's class, and `offset` an `int` word of
/// the integer's offset inside it.
unsafe fn unit(object: *mut CDataObject, class: &CDataClass, offset: i64) -> (*mut u8, usize) {
    let offset = usize::try_from(small(offset)).unwrap_or(0);
    let width = usize::try_from(class.size).unwrap_or(8).min(8);
    // SAFETY: the caller's guarantee; the integer lies inside the structure.
    (unsafe { (*object).address.add(offset) }, width)
}

/// Returns the integer of `width` bytes at `address`, read little-endian.
///
/// # Safety
///
/// `address` holds `width` readable bytes, not aligned of need.
unsafe fn read_unit(address: *const u8, width: usize) -> u64 {
    let mut bytes = [0_u8; 8];
    // SAFETY: the caller's guarantee.
    unsafe { core::ptr::copy_nonoverlapping(address, bytes.as_mut_ptr(), width) };
    u64::from_le_bytes(bytes)
}

/// Returns the value of a bit field as an `int` word the caller owns: `size` bits from bit
/// `bit_offset` of the integer of `class` at `offset`, extended by their sign when the type is
/// signed.
///
/// # Safety
///
/// `object` is a live structure or union, `class` the class the compiler emitted for the
/// field, and the other three `int` words of the field's place.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_get_bits(
    object: *mut CDataObject,
    class: *const CDataClass,
    offset: i64,
    bit_offset: i64,
    size: i64,
) -> i64 {
    // SAFETY: the caller's guarantee.
    let class = unsafe { &*class };
    let (shift, size) = (
        u32::try_from(small(bit_offset)).unwrap_or(0),
        u32::try_from(small(size)).unwrap_or(0),
    );
    // SAFETY: the caller's guarantee.
    let stored = unsafe {
        let (address, width) = unit(object, class, offset);
        read_unit(address, width)
    };
    let bits = stored.checked_shr(shift).unwrap_or(0) & mask(size);
    // A layout gives a bit field one bit or more, so its top bit is bit `size - 1`.
    let top = size.checked_sub(1).map_or(0, |top| bits >> top & 1);
    let value = if signed(class) && top == 1 {
        i128::from(bits) - (1_i128 << size)
    } else {
        i128::from(bits)
    };
    crate::int::value::Integer::from_i128(value).into_word()
}

/// Writes the low `size` bits of the `int` word `value` into a bit field, leaving the other
/// bits of the integer that holds it as they are.
///
/// # Safety
///
/// As for `typy_rt_cdata_get_bits`, and `value` is an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_bits(
    object: *mut CDataObject,
    class: *const CDataClass,
    offset: i64,
    bit_offset: i64,
    size: i64,
    value: i64,
) {
    // SAFETY: the caller's guarantee.
    let class = unsafe { &*class };
    let (shift, size) = (
        u32::try_from(small(bit_offset)).unwrap_or(0),
        u32::try_from(small(size)).unwrap_or(0),
    );
    // SAFETY: the caller's guarantee.
    let low = unsafe { crate::foreign::typy_rt_int_low_bits(value) }.cast_unsigned();
    let field = mask(size).checked_shl(shift).unwrap_or(0);
    // SAFETY: the caller's guarantee.
    unsafe {
        let (address, width) = unit(object, class, offset);
        let stored = read_unit(address, width);
        let written = (stored & !field) | (low.checked_shl(shift).unwrap_or(0) & field);
        core::ptr::copy_nonoverlapping(written.to_le_bytes().as_ptr(), address, width);
    }
}

#[cfg(test)]
mod tests;
