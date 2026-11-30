//! `float` division, floor division, modulo, power and `abs`, as CPython computes them (EXP-03).

#![allow(
    clippy::float_cmp,
    reason = "CPython's special cases test for exact values such as 1.0 and integral exponents"
)]

use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject, raise};
use crate::int::ZERO_DIVISION;
use crate::libm::{absolute, copy_sign, floor, fmod, pow};

/// The C library's error number of a result out of range.
const ERANGE: i32 = 34;

fn zero_division() -> Raising<f64> {
    Raising::error(0.0, raise(ExceptionKind::ZeroDivisionError, ZERO_DIVISION))
}

crate::export_float!(typy_rt_float_divide = float_divide(left: f64, right: f64));

/// Returns `left / right`.
pub(crate) fn float_divide(left: f64, right: f64) -> Raising<f64> {
    if right == 0.0 {
        return zero_division();
    }
    Raising::ok(left / right)
}

/// Returns `divmod(left, right)` for a non-zero `right`, as CPython's `float_divmod` does: the
/// remainder takes the sign of `right`, and the quotient is rounded to the nearest integer to
/// correct the error of `fmod`.
fn divide_and_modulo(left: f64, right: f64) -> (f64, f64) {
    let mut modulo = fmod(left, right);
    let mut quotient = (left - modulo) / right;
    if modulo == 0.0 {
        modulo = copy_sign(0.0, right);
    } else if (right < 0.0) != (modulo < 0.0) {
        modulo += right;
        quotient -= 1.0;
    }
    let floor_quotient = if quotient == 0.0 {
        copy_sign(0.0, left / right)
    } else {
        let whole = floor(quotient);
        if quotient - whole > 0.5 {
            whole + 1.0
        } else {
            whole
        }
    };
    (floor_quotient, modulo)
}

crate::export_float!(typy_rt_float_floor_divide = float_floor_divide(left: f64, right: f64));

/// Returns `left // right`.
pub(crate) fn float_floor_divide(left: f64, right: f64) -> Raising<f64> {
    if right == 0.0 {
        return zero_division();
    }
    Raising::ok(divide_and_modulo(left, right).0)
}

crate::export_float!(typy_rt_float_modulo = float_modulo(left: f64, right: f64));

/// Returns `left % right`, with the sign of `right`.
pub(crate) fn float_modulo(left: f64, right: f64) -> Raising<f64> {
    if right == 0.0 {
        return zero_division();
    }
    Raising::ok(divide_and_modulo(left, right).1)
}

fn is_odd_integer(value: f64) -> bool {
    fmod(absolute(value), 2.0) == 1.0
}

crate::export_float!(typy_rt_float_power = float_power(base: f64, exponent: f64));

/// Returns `base ** exponent` with the special cases of CPython's `float_pow`.
pub(crate) fn float_power(base: f64, exponent: f64) -> Raising<f64> {
    if exponent == 0.0 {
        return Raising::ok(1.0);
    }
    if base.is_nan() {
        return Raising::ok(base);
    }
    if exponent.is_nan() {
        return Raising::ok(if base == 1.0 { 1.0 } else { exponent });
    }
    if exponent.is_infinite() {
        let size = absolute(base);
        let result = if size == 1.0 {
            1.0
        } else if (exponent > 0.0) == (size > 1.0) {
            f64::INFINITY
        } else {
            0.0
        };
        return Raising::ok(result);
    }
    let odd = is_odd_integer(exponent);
    if base.is_infinite() {
        let result = match (exponent > 0.0, odd) {
            (true, true) => base,
            (true, false) => absolute(base),
            (false, true) => copy_sign(0.0, base),
            (false, false) => 0.0,
        };
        return Raising::ok(result);
    }
    if base == 0.0 {
        if exponent < 0.0 {
            return Raising::error(
                0.0,
                raise(ExceptionKind::ZeroDivisionError, "zero to a negative power"),
            );
        }
        return Raising::ok(if odd { base } else { 0.0 });
    }
    let negate = base < 0.0;
    if negate && floor(exponent) != exponent {
        // CPython returns a `complex` here; EXP-04 rejects every program that could reach it.
        return Raising::error(0.0, raise(ExceptionKind::ValueError, "math domain error"));
    }
    let size = absolute(base);
    let negate = negate && odd;
    if size == 1.0 {
        return Raising::ok(if negate { -1.0 } else { 1.0 });
    }
    let result = pow(size, exponent);
    if result.is_infinite() {
        return Raising::error(0.0, out_of_range());
    }
    Raising::ok(if negate { -result } else { result })
}

/// Returns the `OverflowError` of a power too large for a double, holding the arguments
/// `(34, text)`, the `errno` and the C library's text of `ERANGE`, `Numerical result out of
/// range` on Linux and `Result too large` on macOS, as CPython's does, which `str` writes as
/// that tuple (EXC-08).
fn out_of_range() -> *mut ExceptionObject {
    let text = crate::text_file::text_of(ERANGE);
    let mut message = crate::message::MessageBuffer::new();
    message.push_str("(34, '");
    // SAFETY: the text is a live string, owned here.
    unsafe {
        message.push_text(text);
        crate::refcount::typy_rt_decrement(text.cast());
    }
    message.push_str("')");
    let exception = message.raise(ExceptionKind::OverflowError);
    crate::text_file::set_errno_arguments(exception, ERANGE);
    exception
}

/// Returns whether two float items of a tuple are the same, as a container compares them:
/// equal, or of the same bits, one value stored twice (ADR-0171).
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_float_same(left: f64, right: f64) -> bool {
    crate::list::same_float(left.to_bits(), right.to_bits())
}

/// Returns `abs(value)`.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_float_absolute(value: f64) -> f64 {
    absolute(value)
}

#[cfg(test)]
mod tests;
