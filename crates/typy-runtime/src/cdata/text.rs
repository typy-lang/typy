//! The character types of `ctypes`: `c_char`, one byte whose value is `bytes` of it,
//! `c_wchar`, one `wchar_t` whose value is a `str` of one character, and `c_wchar_p`, a string
//! of `wchar_t`, with the `value` and `raw` of arrays of them and their conversions for C
//! calls, as CPython 3.15 gives them (FFI-10). A `wchar_t` is a 32-bit code point on Linux
//! and macOS.

use super::{CDataObject, class_of, held_address, keeper, kept};
use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject, raise};
use crate::message::MessageBuffer;
use crate::string::{StrKind, StrObject};
use crate::word::{inline, inline_value, is_inline};

/// Returns the bytes of a `bytes` object.
///
/// # Safety
///
/// `bytes` is a live `bytes` object.
unsafe fn bytes_of<'a>(bytes: *const StrObject) -> &'a [u8] {
    // SAFETY: the caller's guarantee; a `bytes` holds `length` bytes after its fixed part.
    unsafe {
        core::slice::from_raw_parts(
            crate::string::typy_rt_bytes_data(bytes),
            crate::string::length(bytes),
        )
    }
}

/// Returns a new `str` of the code points `point(index)` for each index below `count`, an
/// invalid one written as U+FFFD.
pub(super) fn str_of_points(count: usize, point: impl Fn(usize) -> u32) -> *mut StrObject {
    let valid = |index| {
        let value = point(index);
        if char::from_u32(value).is_some() {
            value
        } else {
            0xFFFD
        }
    };
    let kind = (0..count).fold(StrKind::Latin1, |kind, index| {
        let needed = StrKind::of(valid(index));
        if needed as usize > kind as usize {
            needed
        } else {
            kind
        }
    });
    let string = crate::string::new_string(count, kind);
    for index in 0..count {
        // SAFETY: the string has room for `count` code points of `kind`.
        unsafe { crate::string::set_code_point(string, index, valid(index)) };
    }
    string
}

/// Returns `bytes` of one byte, which the caller owns.
fn byte_bytes(byte: u8) -> *mut StrObject {
    crate::bytes::from_slice(&[byte])
}

/// Returns the `value` of a `c_char`: `bytes` of its byte, which the caller owns.
///
/// # Safety
///
/// `object` is a live `c_char`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_get_char(object: *mut CDataObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    byte_bytes(unsafe { (*object).address.read() })
}

/// Returns CPython's `TypeError` text for a value `c_char` does not take, whose description
/// is `given`.
fn char_expected(given: &str, length: usize) -> MessageBuffer {
    let mut message = MessageBuffer::new();
    message.push_str("one character bytes, bytearray, or an integer in range(256) expected, not ");
    message.push_str(given);
    if given == "bytes" {
        message.push_str(" of length ");
        message.push_number(i64::try_from(length).unwrap_or(i64::MAX));
    }
    message
}

/// Returns the byte an `int` word stands for, or `None` outside `range(256)`.
fn byte_of(word: i64) -> Option<u8> {
    if !is_inline(word) {
        return None;
    }
    u8::try_from(inline_value(word)).ok()
}

/// Sets a `c_char` to the byte of `bytes`, raising `TypeError` for `bytes` of another length.
///
/// # Safety
///
/// `object` is a live `c_char` and `bytes` a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_char_bytes(
    object: *mut CDataObject,
    bytes: *mut StrObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let data = unsafe { bytes_of(bytes) };
    if let [byte] = data {
        // SAFETY: the caller's guarantee.
        unsafe { (*object).address.write(*byte) };
        return core::ptr::null_mut();
    }
    char_expected("bytes", data.len()).raise(ExceptionKind::TypeError)
}

/// Sets a `c_char` to the byte an `int` word stands for, raising `TypeError` outside
/// `range(256)`.
///
/// # Safety
///
/// `object` is a live `c_char` and `word` an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_char_int(
    object: *mut CDataObject,
    word: i64,
) -> *mut ExceptionObject {
    let Some(byte) = byte_of(word) else {
        return raise(ExceptionKind::TypeError, "integer not in range(256)");
    };
    // SAFETY: the caller's guarantee.
    unsafe { (*object).address.write(byte) };
    core::ptr::null_mut()
}

/// Returns the code point of a `wchar_t` at `address`.
///
/// # Safety
///
/// `address` holds a `wchar_t`, not aligned of need.
unsafe fn wide_at(address: *const u8, index: usize) -> u32 {
    // SAFETY: the caller's guarantee.
    let bytes = unsafe { address.add(index * 4).cast::<[u8; 4]>().read_unaligned() };
    u32::from_ne_bytes(bytes)
}

/// Returns the `value` of a `c_wchar`: a `str` of its character, which the caller owns.
///
/// # Safety
///
/// `object` is a live `c_wchar`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_get_wide_char(object: *mut CDataObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    let point = unsafe { wide_at((*object).address, 0) };
    str_of_points(1, |_| point)
}

/// Returns CPython's `TypeError` text for a `str` of `length` characters given where one
/// character is wanted.
fn wide_char_expected(length: usize) -> MessageBuffer {
    let mut message = MessageBuffer::new();
    message.push_str("a unicode character expected, not a string of length ");
    message.push_number(i64::try_from(length).unwrap_or(i64::MAX));
    message
}

/// Sets a `c_wchar` to the character of `text`, raising `TypeError` for a `str` of another
/// length.
///
/// # Safety
///
/// `object` is a live `c_wchar` and `text` a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_wide_char(
    object: *mut CDataObject,
    text: *mut StrObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let length = unsafe { crate::string::length(text) };
    if length != 1 {
        return wide_char_expected(length).raise(ExceptionKind::TypeError);
    }
    // SAFETY: the caller's guarantee.
    unsafe {
        let point = crate::string::code_point(text, 0);
        (*object).address.cast::<u32>().write_unaligned(point);
    }
    core::ptr::null_mut()
}

/// Returns a new `bytes` holding the code points of `text` as `wchar_t`, then a zero one, the
/// buffer a `c_wchar_p` points to, which the caller owns.
///
/// # Safety
///
/// `text` is a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_wide_text(text: *mut StrObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    let length = unsafe { crate::string::length(text) };
    let size = (length + 1) * 4;
    let bytes = crate::bytes::new_bytes(size);
    // SAFETY: the new `bytes` holds `size` writable bytes, which start at zero here.
    unsafe {
        let data = crate::string::typy_rt_bytes_data(bytes).cast_mut();
        core::ptr::write_bytes(data, 0, size);
        for index in 0..length {
            let point = crate::string::code_point(text, index);
            data.add(index * 4)
                .cast::<[u8; 4]>()
                .write_unaligned(point.to_ne_bytes());
        }
    }
    bytes
}

/// Returns a new `str` of the `wchar_t` string at `address`, up to its zero one, or null for
/// null, which the caller owns.
///
/// # Safety
///
/// `address` is null or a `wchar_t` string ended by a zero one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_str_from_wide_string(address: *const u8) -> *mut StrObject {
    if address.is_null() {
        return core::ptr::null_mut();
    }
    let mut length = 0;
    // SAFETY: the caller's guarantee: the string ends with a zero `wchar_t`.
    while unsafe { wide_at(address, length) } != 0 {
        length += 1;
    }
    // SAFETY: each index is below the string's length.
    str_of_points(length, |index| unsafe { wide_at(address, index) })
}

/// Returns the `value` of a `c_wchar_p`: a `str`, or null for `None`, which the caller owns.
///
/// # Safety
///
/// `object` is a live `c_wchar_p` whose address is null or a `wchar_t` string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_get_wide_text(object: *mut CDataObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    unsafe { typy_rt_str_from_wide_string(held_address(object)) }
}

/// Points a `c_wchar_p` at a buffer of the code points of `text`, which it keeps alive, or at
/// null for null.
///
/// # Safety
///
/// `object` is a live `c_wchar_p` and `text` null or a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_wide_text(
    object: *mut CDataObject,
    text: *mut StrObject,
) {
    // SAFETY: the caller's guarantee.
    unsafe {
        let address = (*object).address;
        if text.is_null() {
            address
                .cast::<*const u8>()
                .write_unaligned(core::ptr::null());
            return;
        }
        let buffer = typy_rt_ctypes_wide_text(text);
        address
            .cast::<*const u8>()
            .write_unaligned(crate::string::typy_rt_bytes_data(buffer));
        kept::keep(&mut (*keeper(object)).kept, address, buffer.cast());
        crate::refcount::typy_rt_decrement(buffer.cast());
    }
}

/// Returns the bytes of an array of `c_char`, its length long.
///
/// # Safety
///
/// `array` is a live array of `c_char`.
unsafe fn array_bytes<'a>(array: *mut CDataObject) -> &'a mut [u8] {
    let length = usize::try_from(class_of(array).length).unwrap_or(0);
    // SAFETY: the caller's guarantee; the buffer holds one byte for each item.
    unsafe { core::slice::from_raw_parts_mut((*array).address, length) }
}

/// Returns the `value` of an array of `c_char`: its bytes up to the first zero one.
///
/// # Safety
///
/// `array` is a live array of `c_char`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_chars_value(array: *mut CDataObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    let data = unsafe { array_bytes(array) };
    let end = data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(data.len());
    crate::bytes::from_slice(&data[..end])
}

/// Returns the `raw` of an array of `c_char`: all its bytes.
///
/// # Safety
///
/// `array` is a live array of `c_char`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_chars_raw(array: *mut CDataObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    crate::bytes::from_slice(unsafe { array_bytes(array) })
}

/// Writes `bytes` at the start of an array of `c_char`, then a zero byte when `value` and
/// there is room, raising `ValueError` when the array is too short, as assigning its `value`,
/// or its `raw` when not `value`, does.
///
/// # Safety
///
/// `array` is a live array of `c_char` and `bytes` a live `bytes`.
unsafe fn write_chars(
    array: *mut CDataObject,
    bytes: *mut StrObject,
    value: bool,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let (data, given) = unsafe { (array_bytes(array), bytes_of(bytes)) };
    if given.len() > data.len() {
        return raise(ExceptionKind::ValueError, "byte string too long");
    }
    data[..given.len()].copy_from_slice(given);
    if value && given.len() < data.len() {
        data[given.len()] = 0;
    }
    core::ptr::null_mut()
}

/// Assigns the `value` of an array of `c_char`.
///
/// # Safety
///
/// `array` is a live array of `c_char` and `bytes` a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_chars_value(
    array: *mut CDataObject,
    bytes: *mut StrObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    unsafe { write_chars(array, bytes, true) }
}

/// Assigns the `raw` of an array of `c_char`.
///
/// # Safety
///
/// `array` is a live array of `c_char` and `bytes` a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_chars_raw(
    array: *mut CDataObject,
    bytes: *mut StrObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    unsafe { write_chars(array, bytes, false) }
}

/// Returns the `value` of an array of `c_wchar`: a `str` of its characters up to the first
/// zero one.
///
/// # Safety
///
/// `array` is a live array of `c_wchar`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_wide_chars_value(array: *mut CDataObject) -> *mut StrObject {
    let length = usize::try_from(class_of(array).length).unwrap_or(0);
    // SAFETY: the caller's guarantee.
    let address = unsafe { (*array).address };
    // SAFETY: each index is below the array's length.
    let end = (0..length)
        .position(|index| unsafe { wide_at(address, index) } == 0)
        .unwrap_or(length);
    // SAFETY: each index is below `end`.
    str_of_points(end, |index| unsafe { wide_at(address, index) })
}

/// Assigns the `value` of an array of `c_wchar`: the characters of `text`, then a zero one
/// when there is room, raising `ValueError` when the array is too short.
///
/// # Safety
///
/// `array` is a live array of `c_wchar` and `text` a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_wide_chars_value(
    array: *mut CDataObject,
    text: *mut StrObject,
) -> *mut ExceptionObject {
    let length = usize::try_from(class_of(array).length).unwrap_or(0);
    // SAFETY: the caller's guarantee.
    let given = unsafe { crate::string::length(text) };
    if given > length {
        return raise(ExceptionKind::ValueError, "string too long");
    }
    // SAFETY: the caller's guarantee; each index is below the array's length.
    unsafe {
        let address = (*array).address;
        for index in 0..given {
            let point = crate::string::code_point(text, index);
            address
                .add(index * 4)
                .cast::<[u8; 4]>()
                .write_unaligned(point.to_ne_bytes());
        }
        if given < length {
            address
                .add(given * 4)
                .cast::<[u8; 4]>()
                .write_unaligned([0; 4]);
        }
    }
    core::ptr::null_mut()
}

/// Returns CPython's `ValueError` for a field of `maximum` items given `given`, of `what`:
/// `bytes` or `string`.
fn too_long(what: &str, given: usize, maximum: usize) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str(what);
    message.push_str(" too long (");
    message.push_number(i64::try_from(given).unwrap_or(i64::MAX));
    message.push_str(", maximum length ");
    message.push_number(i64::try_from(maximum).unwrap_or(i64::MAX));
    message.push_str(")");
    message.raise(ExceptionKind::ValueError)
}

/// Assigns a structure's field that is an array of `c_char`, as CPython assigns it from
/// `bytes`: the bytes, then a zero byte when there is room; `ValueError` when they do not fit
/// (FFI-10).
///
/// # Safety
///
/// `array` is a live array of `c_char` and `bytes` a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_chars_field(
    array: *mut CDataObject,
    bytes: *mut StrObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    let (data, given) = unsafe { (array_bytes(array), bytes_of(bytes)) };
    if given.len() > data.len() {
        return too_long("bytes", given.len(), data.len());
    }
    // SAFETY: the caller's guarantee.
    unsafe { write_chars(array, bytes, true) }
}

/// Assigns a structure's field that is an array of `c_wchar`, as CPython assigns it from a
/// `str`: the characters, then a zero one when there is room; `ValueError` when they do not
/// fit (FFI-10).
///
/// # Safety
///
/// `array` is a live array of `c_wchar` and `text` a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_wide_chars_field(
    array: *mut CDataObject,
    text: *mut StrObject,
) -> *mut ExceptionObject {
    let length = usize::try_from(class_of(array).length).unwrap_or(0);
    // SAFETY: the caller's guarantee.
    let given = unsafe { crate::string::length(text) };
    if given > length {
        return too_long("string", given, length);
    }
    // SAFETY: the caller's guarantee.
    unsafe { typy_rt_cdata_set_wide_chars_value(array, text) }
}

/// Returns CPython's `ctypes.ArgumentError` for the argument at `position`, an `int` word
/// counting from 1, of `TypeError` text `text`.
fn argument_error(position: i64, text: &MessageBuffer) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("argument ");
    message.push_number(inline_value(position));
    message.push_str(": TypeError: ");
    message.push_buffer(text);
    message.raise(ExceptionKind::ArgumentError)
}

/// Returns the byte of `bytes` as an `int` word for a `c_char` argument at `position`, or
/// raises `ctypes.ArgumentError` for `bytes` of another length.
///
/// # Safety
///
/// `bytes` is a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_char_argument(
    bytes: *mut StrObject,
    position: i64,
) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    let data = unsafe { bytes_of(bytes) };
    match data {
        [byte] => Raising::ok(inline(i64::from(*byte)).unwrap_or(0)),
        _ => Raising::error(
            0,
            argument_error(position, &char_expected("bytes", data.len())),
        ),
    }
}

/// Returns an `int` word for a `c_char` argument at `position`, or raises
/// `ctypes.ArgumentError` outside `range(256)`.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_ctypes_char_int_argument(word: i64, position: i64) -> Raising<i64> {
    if byte_of(word).is_some() {
        return Raising::ok(word);
    }
    let mut text = MessageBuffer::new();
    text.push_str("integer not in range(256)");
    Raising::error(0, argument_error(position, &text))
}

/// Returns the code point of `text` as an `int` word for a `c_wchar` argument at `position`,
/// or raises `ctypes.ArgumentError` for a `str` of another length.
///
/// # Safety
///
/// `text` is a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_wide_char_argument(
    text: *mut StrObject,
    position: i64,
) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    let length = unsafe { crate::string::length(text) };
    if length != 1 {
        return Raising::error(0, argument_error(position, &wide_char_expected(length)));
    }
    // SAFETY: the string holds one code point.
    let point = unsafe { crate::string::code_point(text, 0) };
    Raising::ok(inline(i64::from(point)).unwrap_or(0))
}

/// Returns `bytes` of the byte a C function gave for a `c_char` result, which the caller owns.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_bytes_from_char(byte: i64) -> *mut StrObject {
    byte_bytes(u8::try_from(byte & 0xFF).unwrap_or(0))
}

/// Returns a `str` of the code point a C function gave for a `c_wchar` result, which the
/// caller owns.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_str_from_wide_char(point: i64) -> *mut StrObject {
    let point = u32::try_from(point & 0xFFFF_FFFF).unwrap_or(0);
    str_of_points(1, |_| point)
}

#[cfg(test)]
mod tests;
