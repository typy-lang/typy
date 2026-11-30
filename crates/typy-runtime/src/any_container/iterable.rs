//! The builtins that combine the items of an iterable an `Any` value holds: `sum`, which adds
//! them as CPython 3.14 adds them, and `dict`, which takes them as `dict.update` takes pairs
//! (TYP-25).

use super::binary::{in_place_call, typy_rt_any_binary};
use crate::exception::ExceptionKind;
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_FLOAT_TYPE_ID, BOXED_INT_TYPE_ID,
    BYTEARRAY_TYPE_ID, BYTES_TYPE_ID, INSTANCE_TYPE_ID, NONE_OBJECT_TYPE_ID, ObjectHeader,
    STR_TYPE_ID,
};
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_int_decrement};
use crate::{ExceptionObject, Raising};

/// Returns `sum(iterable, start)` as an object with a reference of its own, or the error
/// CPython raises: the `TypeError` of an iterable it cannot go over, of a `start` that is
/// text, or of an item `+` does not add. `adder`, a function of two objects, or `None` in a
/// program where no class defines `__add__` or `__radd__`, adds a total and an item when
/// either is an instance of a class.
///
/// # Safety
///
/// Each points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_sum(
    iterable: *mut ObjectHeader,
    start: *mut ObjectHeader,
    adder: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee; each item is the iterator's until its next step.
    unsafe {
        // CPython asks for the iterator before it looks at `start`.
        let made = crate::iterator::typy_rt_any_iterator(iterable);
        if !made.exception.is_null() {
            return Raising::error(failed, made.exception);
        }
        let iterator = made.value;
        if let Some(text) = refused_start(start) {
            typy_rt_decrement(iterator.cast());
            let mut message = MessageBuffer::new();
            message.push_str(text);
            return Raising::error(failed, message.raise(ExceptionKind::TypeError));
        }
        let mut total = Total::of(start);
        loop {
            let stepped =
                crate::iterator::typy_rt_iterator_advance(iterator, crate::word::small(0));
            if !stepped.value {
                typy_rt_decrement(iterator.cast());
                if stepped.exception.is_null() {
                    return Raising::ok(total.object());
                }
                total.release();
                return Raising::error(failed, stepped.exception);
            }
            let item = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(crate::iterator::typy_rt_iterator_item(iterator)).unwrap_or(0),
            );
            match total.add(item, adder) {
                Ok(next) => total = next,
                Err(exception) => {
                    typy_rt_decrement(iterator.cast());
                    return Raising::error(failed, exception);
                }
            }
        }
    }
}

/// Returns `dict(iterable)`: a new dict of open keys and values, which takes the entries of a
/// dict, or the pairs another iterable gives, as `dict.update` takes them.
///
/// # Safety
///
/// `iterable` points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_dict(
    iterable: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let open = crate::word::small(usize::try_from(crate::list::OPEN_ITEMS).unwrap_or(0));
    let made = crate::dict::typy_rt_dict_new(open, 0, open, 0, crate::word::small(0));
    // SAFETY: the caller's guarantee; the dict is released when the update fails.
    unsafe {
        let updated = in_place_call(made.cast(), "update", iterable);
        typy_rt_decrement(made.cast());
        updated
    }
}

/// The running total of `sum`, held in the form CPython 3.14 holds it, since the form decides
/// how a `float` total is rounded.
enum Total {
    /// An exact `int` within a C `long`, which `int` and `bool` items add to as integers.
    Long(i64),
    /// A `float`, and the sum of the rounding errors so far, which Neumaier's improvement of
    /// Kahan's summation adds back at the end.
    Float { high: f64, low: f64 },
    /// Any other object, with a reference of its own, which each item is added to with `+`.
    Object(*mut ObjectHeader),
}

impl Total {
    /// Returns the total `sum` starts from: an `int` within a C `long` or a `float` by its
    /// value, and any other object as it is.
    ///
    /// # Safety
    ///
    /// `start` points to a live object.
    unsafe fn of(start: *mut ObjectHeader) -> Self {
        // SAFETY: the caller's guarantee.
        unsafe {
            match (*start).type_id {
                BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID => {
                    if let Some(value) = long_of(start) {
                        return Self::Long(value);
                    }
                }
                BOXED_FLOAT_TYPE_ID => {
                    return Self::Float {
                        high: crate::boxed::typy_rt_unbox_float(start),
                        low: 0.0,
                    };
                }
                _ => {}
            }
            crate::refcount::typy_rt_increment(start);
        }
        Self::Object(start)
    }

    /// Returns the total after `item`, or the error of adding it, after which the total is
    /// released.
    ///
    /// # Safety
    ///
    /// `item` points to a live object, and an object total is live.
    unsafe fn add(
        self,
        item: *mut ObjectHeader,
        adder: *mut ObjectHeader,
    ) -> Result<Self, *mut ExceptionObject> {
        // SAFETY: the caller's guarantee; each object made here is released or returned.
        unsafe {
            match self {
                Self::Long(total) => {
                    if integral(item)
                        && let Some(sum) = long_of(item).and_then(|value| total.checked_add(value))
                    {
                        return Ok(Self::Long(sum));
                    }
                    // An item that is no `int`, or a sum past a C `long`, is added as an
                    // object, and a `float` result goes on with compensated sums.
                    let boxed = boxed_long(total);
                    let result = added(boxed, item, adder);
                    typy_rt_decrement(boxed);
                    let result = result?;
                    if (*result).type_id == BOXED_FLOAT_TYPE_ID {
                        let high = crate::boxed::typy_rt_unbox_float(result);
                        typy_rt_decrement(result);
                        return Ok(Self::Float { high, low: 0.0 });
                    }
                    Ok(Self::Object(result))
                }
                Self::Float { high, low } => {
                    let value = match (*item).type_id {
                        BOXED_FLOAT_TYPE_ID => Some(crate::boxed::typy_rt_unbox_float(item)),
                        BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID => {
                            Some(float_of(item)?)
                        }
                        _ => None,
                    };
                    if let Some(value) = value {
                        return Ok(compensated(high, low, value));
                    }
                    let boxed = crate::boxed::typy_rt_box_float(rounded(high, low));
                    let result = added(boxed, item, adder);
                    typy_rt_decrement(boxed);
                    Ok(Self::Object(result?))
                }
                Self::Object(total) => {
                    let result = added(total, item, adder);
                    typy_rt_decrement(total);
                    Ok(Self::Object(result?))
                }
            }
        }
    }

    /// Returns the total as an object with a reference of its own.
    fn object(self) -> *mut ObjectHeader {
        match self {
            // SAFETY: the word is the caller's own.
            Self::Long(total) => unsafe { boxed_long(total) },
            Self::Float { high, low } => crate::boxed::typy_rt_box_float(rounded(high, low)),
            Self::Object(total) => total,
        }
    }

    /// Releases an object total.
    ///
    /// # Safety
    ///
    /// An object total is live.
    unsafe fn release(self) {
        if let Self::Object(total) = self {
            // SAFETY: the caller's guarantee.
            unsafe { typy_rt_decrement(total) };
        }
    }
}

/// Returns `high` and `low` after adding `value` as CPython's `cs_add` does: `high` takes the
/// rounded sum, and `low` the rounding error.
fn compensated(high: f64, low: f64, value: f64) -> Total {
    let sum = high + value;
    let error = if high.abs() >= value.abs() {
        (high - sum) + value
    } else {
        (value - sum) + high
    };
    Total::Float {
        high: sum,
        low: low + error,
    }
}

/// Returns a compensated sum as one `float`, as CPython's `cs_to_double` does: the error is
/// left out when it is zero, which keeps the sign of `-0.0`, and when it is not finite, which
/// keeps an infinite sum from becoming a NaN.
fn rounded(high: f64, low: f64) -> f64 {
    if low != 0.0 && low.is_finite() {
        high + low
    } else {
        high
    }
}

/// Returns the message of the `TypeError` CPython raises for a `start` of text.
///
/// # Safety
///
/// `start` points to a live object.
unsafe fn refused_start(start: *mut ObjectHeader) -> Option<&'static str> {
    // SAFETY: the caller's guarantee.
    match unsafe { (*start).type_id } {
        STR_TYPE_ID => Some("sum() can't sum strings [use ''.join(seq) instead]"),
        BYTES_TYPE_ID => Some("sum() can't sum bytes [use b''.join(seq) instead]"),
        BYTEARRAY_TYPE_ID => Some("sum() can't sum bytearray [use b''.join(seq) instead]"),
        _ => None,
    }
}

/// Returns `left + right` as an object with a reference of its own: two integers by their
/// values, two numbers of which one is a `float` as floats, and other operands as `+` combines
/// the containers `Any` values hold.
///
/// # Safety
///
/// Both point to live objects.
unsafe fn added(
    left: *mut ObjectHeader,
    right: *mut ObjectHeader,
    adder: *mut ObjectHeader,
) -> Result<*mut ObjectHeader, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; each word unboxed here is released.
    unsafe {
        if integral(left) && integral(right) {
            let (first, second) = (
                crate::boxed::typy_rt_unbox_int(left),
                crate::boxed::typy_rt_unbox_int(right),
            );
            let sum = crate::int::typy_rt_int_add(first, second);
            let boxed = crate::boxed::typy_rt_box_int(sum);
            for word in [first, second, sum] {
                typy_rt_int_decrement(word);
            }
            return Ok(boxed);
        }
        if numeric(left) && numeric(right) {
            let sum = float_of(left)? + float_of(right)?;
            return Ok(crate::boxed::typy_rt_box_float(sum));
        }
        // An instance of a class adds through the class's own `+`, which the program's adder
        // reaches (TYP-25).
        let instance = |object: *mut ObjectHeader| (*object).type_id == INSTANCE_TYPE_ID;
        let result = if (*adder).type_id != NONE_OBJECT_TYPE_ID
            && (instance(left) || instance(right))
        {
            let open = crate::list::ItemType::of(crate::list::OPEN_ITEMS, core::ptr::null());
            let arguments = crate::list::new_list(open, 2);
            crate::list::push_retained(arguments, left.expose_provenance() as u64);
            crate::list::push_retained(arguments, right.expose_provenance() as u64);
            let kind = crate::word::small(usize::try_from(crate::list::OPEN_ITEMS).unwrap_or(0));
            let keywords = crate::dict::typy_rt_dict_new(kind, 0, kind, 0, crate::word::small(0));
            let result = crate::function::typy_rt_any_call(adder, arguments, keywords);
            typy_rt_decrement(arguments.cast());
            typy_rt_decrement(keywords.cast());
            result
        } else {
            let symbol = crate::string::from_str("+");
            let result = typy_rt_any_binary(left, right, symbol);
            typy_rt_decrement(symbol.cast());
            result
        };
        if result.exception.is_null() {
            Ok(result.value)
        } else {
            Err(result.exception)
        }
    }
}

/// Returns true for an `int` or a `bool`.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn integral(object: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    let type_id = unsafe { (*object).type_id };
    matches!(
        type_id,
        BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID
    )
}

/// Returns true for an `int`, a `bool` or a `float`.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn numeric(object: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe { integral(object) || (*object).type_id == BOXED_FLOAT_TYPE_ID }
}

/// Returns the value of an `int` or a `bool` when it fits a C `long`.
///
/// # Safety
///
/// `object` points to a live `int` or `bool`.
unsafe fn long_of(object: *mut ObjectHeader) -> Option<i64> {
    // SAFETY: the caller's guarantee; the word is released.
    unsafe {
        let word = crate::boxed::typy_rt_unbox_int(object);
        let value = crate::int::value::Integer::from_word(word)
            .to_i128()
            .and_then(|value| i64::try_from(value).ok());
        typy_rt_int_decrement(word);
        value
    }
}

/// Returns `value` as a boxed `int`.
///
/// # Safety
///
/// None beyond the runtime's own: the word made here is released.
unsafe fn boxed_long(value: i64) -> *mut ObjectHeader {
    let word = crate::int::value::Integer::from_i128(i128::from(value)).into_word();
    // SAFETY: the word is a new one of this function's own.
    unsafe {
        let boxed = crate::boxed::typy_rt_box_int(word);
        typy_rt_int_decrement(word);
        boxed
    }
}

/// Returns the number an `int`, a `bool` or a `float` holds as a `float`, or CPython's
/// `OverflowError` for an `int` too large for one.
///
/// # Safety
///
/// `object` points to a live `int`, `bool` or `float`.
unsafe fn float_of(object: *mut ObjectHeader) -> Result<f64, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; the word is released.
    unsafe {
        if (*object).type_id == BOXED_FLOAT_TYPE_ID {
            return Ok(crate::boxed::typy_rt_unbox_float(object));
        }
        let word = crate::boxed::typy_rt_unbox_int(object);
        let converted = crate::float::int_to_float(word);
        typy_rt_int_decrement(word);
        if converted.exception.is_null() {
            Ok(converted.value)
        } else {
            Err(converted.exception)
        }
    }
}

#[cfg(test)]
mod tests;
