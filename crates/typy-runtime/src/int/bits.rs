//! The methods of `int` and `float` that read or make their bits: `bit_length`, `bit_count`,
//! `to_bytes`, `int.from_bytes`, `float.as_integer_ratio` and `float.is_integer`, with
//! CPython's results and errors (LIB-37).

use super::limbs::Limbs;
use super::natural::shift_left;
use super::value::Integer;
use crate::Raising;
use crate::exception::{ExceptionKind, raise};
use crate::string::StrObject;
use crate::word::{inline, inline_value, is_inline};

/// Returns the magnitude of an `int` word as limbs, least significant first, without leading
/// zero limbs, and whether it is negative.
///
/// # Safety
///
/// `word` is a live `int` word.
unsafe fn magnitude(word: i64) -> (Limbs, bool) {
    if is_inline(word) {
        let value = inline_value(word);
        let mut limbs = Limbs::from_slice(&[value.unsigned_abs()]);
        limbs.trim();
        return (limbs, value < 0);
    }
    // SAFETY: the caller passes a live large integer.
    let integer = unsafe { Integer::from_word(word) };
    let mut limbs = integer.magnitude;
    limbs.trim();
    (limbs, integer.negative)
}

/// Returns the number of bits of `limbs`, a magnitude without leading zero limbs.
fn bits_of(limbs: &[u64]) -> u64 {
    match limbs.last() {
        None => 0,
        Some(top) => {
            let below = u64::try_from(limbs.len() - 1).unwrap_or(u64::MAX);
            below * 64 + u64::from(64 - top.leading_zeros())
        }
    }
}

/// Returns the `int` word of a count, which fits the inline range.
fn count_word(count: u64) -> i64 {
    i64::try_from(count).ok().and_then(inline).unwrap_or(1)
}

/// Returns `int.bit_length()`: the number of bits of the magnitude, 0 for 0.
///
/// # Safety
///
/// `word` is a live `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_bit_length(word: i64) -> i64 {
    // SAFETY: the caller's guarantee.
    let (limbs, _) = unsafe { magnitude(word) };
    count_word(bits_of(limbs.as_slice()))
}

/// Returns `int.bit_count()`: the number of ones in the magnitude.
///
/// # Safety
///
/// `word` is a live `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_bit_count(word: i64) -> i64 {
    // SAFETY: the caller's guarantee.
    let (limbs, _) = unsafe { magnitude(word) };
    count_word(
        limbs
            .as_slice()
            .iter()
            .map(|limb| u64::from(limb.count_ones()))
            .sum(),
    )
}

/// Returns whether `byteorder` is `"little"`, `"big"`, or `None` for any other text.
///
/// # Safety
///
/// `byteorder` points to a live `str`.
unsafe fn little_endian(byteorder: *const StrObject) -> Option<bool> {
    // SAFETY: the caller's guarantee.
    match unsafe { crate::string::ascii_bytes(byteorder) } {
        Some(b"little") => Some(true),
        Some(b"big") => Some(false),
        _ => None,
    }
}

/// Raises CPython's `ValueError` for a `byteorder` other than `"little"` or `"big"`.
fn bad_byteorder<T: Copy>(failed: T) -> Raising<T> {
    Raising::error(
        failed,
        raise(
            ExceptionKind::ValueError,
            "byteorder must be either 'little' or 'big'",
        ),
    )
}

/// Returns `value.to_bytes(length, byteorder, signed=signed)`: the value in `length` bytes,
/// two's complement when `signed`, raising CPython's `ValueError` for a bad `byteorder` or a
/// negative length and `OverflowError` for a value that does not fit.
///
/// # Safety
///
/// `word` and `length` are live `int` words, and `byteorder` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_to_bytes(
    word: i64,
    length: i64,
    byteorder: *const StrObject,
    signed: bool,
) -> Raising<*mut StrObject> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee.
    let Some(little) = (unsafe { little_endian(byteorder) }) else {
        return bad_byteorder(failed);
    };
    // SAFETY: the caller's guarantee.
    let (count, count_negative) = unsafe { magnitude(length) };
    if count_negative {
        return Raising::error(
            failed,
            // CPython 3.15's wording; 3.12 to 3.14 say "length argument must be
            // non-negative" (STD-05).
            raise(ExceptionKind::ValueError, "length cannot be negative"),
        );
    }
    let size = match count.as_slice() {
        [] => 0,
        [one] => match usize::try_from(*one) {
            Ok(size) if isize::try_from(size).is_ok() => size,
            _ => return too_large(failed),
        },
        _ => return too_large(failed),
    };
    // SAFETY: the caller's guarantee.
    let (limbs, negative) = unsafe { magnitude(word) };
    if negative && !signed {
        return Raising::error(
            failed,
            raise(
                ExceptionKind::OverflowError,
                "can't convert negative int to unsigned",
            ),
        );
    }
    let limbs = limbs.as_slice();
    if !fits(limbs, negative, signed, size) {
        return Raising::error(
            failed,
            raise(ExceptionKind::OverflowError, "int too big to convert"),
        );
    }
    let object = crate::bytes::new_bytes(size);
    // Two's complement of a negative value: every bit flipped, then one added, from the least
    // significant byte.
    let mut carry = negative;
    for index in 0..size {
        let limb = limbs.get(index / 8).copied().unwrap_or(0);
        let mut byte = u8::try_from((limb >> ((index % 8) * 8)) & 0xff).unwrap_or(0);
        if negative {
            let (sum, overflowed) = (!byte).overflowing_add(u8::from(carry));
            byte = sum;
            carry = carry && overflowed;
        }
        let place = if little { index } else { size - 1 - index };
        // SAFETY: the bytes are new and hold `size` bytes.
        unsafe { crate::string::set_code_point(object, place, u32::from(byte)) };
    }
    Raising::ok(object)
}

/// Returns whether a magnitude fits `size` bytes: below `2 ** (8 * size)` unsigned, below
/// `2 ** (8 * size - 1)` signed and not negative, and at most that when negative.
fn fits(limbs: &[u64], negative: bool, signed: bool, size: usize) -> bool {
    let bits = bits_of(limbs);
    let room = u64::try_from(size).unwrap_or(u64::MAX).saturating_mul(8);
    if !signed {
        return bits <= room;
    }
    if room == 0 {
        return limbs.is_empty();
    }
    if bits < room {
        return true;
    }
    // A negative value may take `2 ** (room - 1)` itself, whose bits are one followed by
    // zeros.
    negative
        && bits == room
        && limbs.iter().enumerate().all(|(index, limb)| {
            let top = index + 1 == limbs.len();
            if top {
                limb.is_power_of_two()
            } else {
                *limb == 0
            }
        })
}

/// Raises CPython's `OverflowError` for a length past `sys.maxsize`.
fn too_large<T: Copy>(failed: T) -> Raising<T> {
    Raising::error(
        failed,
        raise(
            ExceptionKind::OverflowError,
            "Python int too large to convert to C ssize_t",
        ),
    )
}

/// Returns `int.from_bytes(data, byteorder, signed=signed)`: the integer the bytes hold,
/// read as two's complement when `signed`, raising CPython's `ValueError` for a bad
/// `byteorder`.
///
/// # Safety
///
/// `data` points to a live `bytes`, and `byteorder` to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_from_bytes(
    data: *const StrObject,
    byteorder: *const StrObject,
    signed: bool,
) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    let Some(little) = (unsafe { little_endian(byteorder) }) else {
        return bad_byteorder(1);
    };
    // SAFETY: the caller passes live bytes, one byte a code point.
    let bytes: &[u8] = unsafe {
        let size = crate::string::length(data);
        core::slice::from_raw_parts(crate::string::latin1_data(data.cast_mut()), size)
    };
    let size = bytes.len();
    // The byte of significance `index`, the least significant first.
    let at = |index: usize| {
        if little {
            bytes[index]
        } else {
            bytes[size - 1 - index]
        }
    };
    let negative = signed && size > 0 && at(size - 1) & 0x80 != 0;
    let mut limbs = Limbs::zeros(size.div_ceil(8));
    let mut carry = negative;
    for index in 0..size {
        let mut byte = at(index);
        if negative {
            let (sum, overflowed) = (!byte).overflowing_add(u8::from(carry));
            byte = sum;
            carry = carry && overflowed;
        }
        limbs.as_mut_slice()[index / 8] |= u64::from(byte) << ((index % 8) * 8);
    }
    limbs.trim();
    let negative = negative && !limbs.is_zero();
    Raising::ok(
        Integer {
            negative,
            magnitude: limbs,
        }
        .into_word(),
    )
}

/// Returns part `part` of `value.as_integer_ratio()`: 0 for the numerator, 1 for the
/// denominator, the smallest integers whose ratio is exactly the value; an infinity raises
/// `OverflowError` and a NaN `ValueError`, with CPython's messages.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_float_ratio(value: f64, part: i64) -> Raising<i64> {
    if value.is_nan() {
        return Raising::error(
            1,
            raise(
                ExceptionKind::ValueError,
                "cannot convert NaN to integer ratio",
            ),
        );
    }
    if value.is_infinite() {
        return Raising::error(
            1,
            raise(
                ExceptionKind::OverflowError,
                "cannot convert Infinity to integer ratio",
            ),
        );
    }
    let (mut mantissa, mut exponent) = parts(value);
    // The fraction is reduced: a power of two the mantissa holds leaves the denominator.
    if mantissa != 0 && exponent < 0 {
        let shift = mantissa.trailing_zeros().min(exponent.unsigned_abs());
        mantissa >>= shift;
        exponent += i32::try_from(shift).unwrap_or(0);
    }
    if mantissa == 0 {
        exponent = 0;
    }
    let numerator_part = inline_value(part) == 0;
    let (limbs, negative) = if numerator_part {
        let shifted = shift_left(&[mantissa], u64::from(exponent.max(0).unsigned_abs()));
        (shifted, value < 0.0 && mantissa != 0)
    } else {
        (
            shift_left(&[1], u64::from(exponent.min(0).unsigned_abs())),
            false,
        )
    };
    let mut magnitude = limbs;
    magnitude.trim();
    Raising::ok(
        Integer {
            negative,
            magnitude,
        }
        .into_word(),
    )
}

/// Returns a finite `value`'s magnitude as `mantissa * 2 ** exponent`, the mantissa a whole
/// number below `2 ** 53`.
fn parts(value: f64) -> (u64, i32) {
    let bits = value.to_bits();
    let stored = i32::try_from((bits >> 52) & 0x7ff).unwrap_or(0);
    let fraction = bits & ((1 << 52) - 1);
    if stored == 0 {
        // A subnormal number has no hidden bit and the smallest exponent.
        (fraction, -1074)
    } else {
        (fraction | (1 << 52), stored - 1075)
    }
}

/// Returns `value.is_integer()`: true for a finite value with no fraction.
#[unsafe(no_mangle)]
#[allow(
    clippy::float_cmp,
    reason = "a whole number is exactly its floor, as CPython's float.is_integer tests it"
)]
pub extern "C" fn typy_rt_float_is_integer(value: f64) -> bool {
    value.is_finite() && crate::libm::floor(value) == value
}

#[cfg(test)]
mod tests;
