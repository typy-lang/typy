//! The errors CPython raises for an operation on `Any` values that no type of theirs defines,
//! written from the types of the values when the program runs (TYP-25, ADR-0125).

use crate::ExceptionObject;
use crate::exception::ExceptionKind;
use crate::message::MessageBuffer;
use crate::string::StrObject;
use crate::type_object::TypeObject;

/// Returns the `TypeError` CPython 3.15 raises for the builtin `name` given an argument of the
/// type `first`, the second argument being of the type `second`: `bad operand type for abs():
/// 'list'`, or `'str' object cannot be interpreted as an integer`.
///
/// # Safety
///
/// `name` points to a live `str`, and `first` and `second` to live type objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_builtin_error(
    name: *const StrObject,
    first: *const TypeObject,
    second: *const TypeObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let (name, first, second) = unsafe {
        (
            crate::string::ascii_bytes(name).unwrap_or_default(),
            (*first).name(),
            (*second).name(),
        )
    };
    let mut message = MessageBuffer::new();
    // An index of a container names the container, as each type words its own error.
    if let Some(container) = name.strip_suffix(b" index") {
        let parts: [&str; 3] = match container {
            b"str" => ["string indices must be integers, not '", first, "'"],
            b"bytes" => ["byte indices must be integers or slices, not ", first, ""],
            _ => [
                core::str::from_utf8(container).unwrap_or_default(),
                " indices must be integers or slices, not ",
                first,
            ],
        };
        for part in parts {
            message.push_str(part);
        }
        return message.raise(ExceptionKind::TypeError);
    }
    let parts: [&str; 5] = match name {
        b"abs" => ["bad operand type for abs(): '", first, "'", "", ""],
        b"int" => [
            "int() argument must be a string, a bytes-like object or a real number, not '",
            first,
            "'",
            "",
            "",
        ],
        b"float" => [
            "float() argument must be a string or a real number, not '",
            first,
            "'",
            "",
            "",
        ],
        b"round" => ["type ", first, " doesn't define __round__ method", "", ""],
        b"ord" => [
            "ord() expected string of length 1, but ",
            first,
            " found",
            "",
            "",
        ],
        b"divmod" => [
            "unsupported operand type(s) for divmod(): '",
            first,
            "' and '",
            second,
            "'",
        ],
        _ => [
            "'",
            first,
            "' object cannot be interpreted as an integer",
            "",
            "",
        ],
    };
    for part in parts {
        message.push_str(part);
    }
    message.raise(ExceptionKind::TypeError)
}

/// Returns the `AttributeError` of reading `name`, or calling it, on `object`, a value of the
/// type `found` that has no such attribute: `'int' object has no attribute 'upper'`, or for a
/// class, `type object 'C' has no attribute 'x'`, as CPython words it (CLS-39).
///
/// # Safety
///
/// `found` points to a live type object, `object` is the value's word, the address of a live
/// type object when `found` is `type`, and `name` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_attribute_error(
    found: *const TypeObject,
    object: u64,
    name: *const StrObject,
) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    // SAFETY: the caller's guarantee.
    unsafe {
        if core::ptr::eq(found, &raw const crate::type_object::TYPE) {
            let class = core::ptr::with_exposed_provenance::<TypeObject>(
                usize::try_from(object).unwrap_or(0),
            );
            message.push_str("type object '");
            message.push_str((*class).name());
            message.push_str("' has no attribute '");
        } else {
            message.push_str("'");
            message.push_str((*found).name());
            message.push_str("' object has no attribute '");
        }
        message.push_text(name);
    }
    message.push_str("'");
    message.raise(ExceptionKind::AttributeError)
}

/// Returns the `AttributeError` of assigning `name` on a value whose type has no such
/// attribute, as CPython 3.15 words it: `'int' object has no attribute 'x' and no __dict__
/// for setting new attributes` (STD-05).
///
/// # Safety
///
/// `found` points to a live type object, and `name` to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_store_error(
    found: *const TypeObject,
    name: *const StrObject,
) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("'");
    // SAFETY: the caller's guarantee.
    unsafe {
        message.push_str((*found).name());
        message.push_str("' object has no attribute '");
        message.push_text(name);
    }
    message.push_str("' and no __dict__ for setting new attributes");
    message.raise(ExceptionKind::AttributeError)
}

/// Returns the `TypeError` of a binary operator that neither operand's type defines for the
/// other, worded as CPython words it: `can only concatenate str (not "int") to str` for `+`
/// of a `str`, a list or a tuple, `can't concat int to bytes` for `+` of bytes, `can't
/// multiply sequence by non-int of type 'float'` for `*` of a sequence, and `unsupported
/// operand type(s) for -: 'str' and 'str'` otherwise.
///
/// # Safety
///
/// `symbol` points to a live `str`, and `left` and `right` to live type objects.
pub(crate) unsafe fn typy_rt_any_operands_error(
    symbol: *const StrObject,
    left: *const TypeObject,
    right: *const TypeObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let (operator, left, right) = unsafe {
        (
            crate::string::ascii_bytes(symbol).unwrap_or_default(),
            (*left).name(),
            (*right).name(),
        )
    };
    let mut message = MessageBuffer::new();
    match (operator, left) {
        (b"+", "str" | "list" | "tuple") => {
            message.push_str("can only concatenate ");
            message.push_str(left);
            message.push_str(" (not \"");
            message.push_str(right);
            message.push_str("\") to ");
            message.push_str(left);
        }
        (b"+", "bytes" | "bytearray") => {
            message.push_str("can't concat ");
            message.push_str(right);
            message.push_str(" to ");
            message.push_str(left);
        }
        (b"*", _) if is_sequence(left) || is_sequence(right) => {
            let other = if is_sequence(left) { right } else { left };
            message.push_str("can't multiply sequence by non-int of type '");
            message.push_str(other);
            message.push_str("'");
        }
        _ => {
            message.push_str("unsupported operand type(s) for ");
            // SAFETY: the caller's guarantee.
            unsafe { message.push_text(symbol) };
            // CPython names `pow` beside `**`, which raises the same error.
            if operator == b"**" {
                message.push_str(" or pow()");
            }
            message.push_str(": '");
            message.push_str(left);
            message.push_str("' and '");
            message.push_str(right);
            message.push_str("'");
        }
    }
    message.raise(ExceptionKind::TypeError)
}

/// Returns true for the name of a built-in sequence type, which `*` repeats.
fn is_sequence(name: &str) -> bool {
    matches!(name, "str" | "list" | "tuple" | "bytes" | "bytearray")
}

/// Returns the `TypeError` of a unary operator the operand's type does not define:
/// `bad operand type for unary -: 'str'`.
///
/// # Safety
///
/// `symbol` points to a live `str`, and `found` to a live type object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_unary_error(
    symbol: *const StrObject,
    found: *const TypeObject,
) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("bad operand type for unary ");
    // SAFETY: the caller's guarantee.
    unsafe {
        message.push_text(symbol);
        message.push_str(": '");
        message.push_str((*found).name());
    }
    message.push_str("'");
    message.raise(ExceptionKind::TypeError)
}

#[cfg(test)]
mod tests;
