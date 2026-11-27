//! The calendar of the C library, which `time.gmtime`, `time.localtime`, `time.mktime`,
//! `time.strftime` and the time zone of `time` read (LIB-30). A broken-down time is a list of
//! `int`s in CPython's order and units: year, month, day, hour, minute, second, weekday from
//! Monday as 0, day of the year from 1, the daylight saving flag, and the offset from UTC in
//! seconds.

use core::ffi::c_char;

use crate::exception::{ExceptionKind, raise};
use crate::list::{ItemKind, ItemType, ListObject};
use crate::string::StrObject;
use crate::{Raising, RaisingFloat};

/// The `struct tm` of the C library, laid out alike on Linux and macOS.
#[repr(C)]
#[derive(Clone, Copy)]
struct Tm {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    weekday: i32,
    yearday: i32,
    daylight: i32,
    offset: i64,
    zone: *const c_char,
}

impl Default for Tm {
    fn default() -> Self {
        Self {
            second: 0,
            minute: 0,
            hour: 0,
            day: 0,
            month: 0,
            year: 0,
            weekday: 0,
            yearday: 0,
            daylight: 0,
            offset: 0,
            zone: core::ptr::null(),
        }
    }
}

unsafe extern "C" {
    fn gmtime_r(time: *const i64, result: *mut Tm) -> *mut Tm;
    fn localtime_r(time: *const i64, result: *mut Tm) -> *mut Tm;
    fn mktime(tm: *mut Tm) -> i64;
    fn strftime(buffer: *mut u8, size: usize, format: *const c_char, tm: *const Tm) -> usize;
    fn tzset();
    fn time(found: *mut i64) -> i64;
}

/// Returns the broken-down time of `seconds`, in local time or in UTC, or the error CPython
/// raises for a time the system cannot break down.
fn broken(seconds: f64, local: bool) -> Result<Tm, *mut crate::ExceptionObject> {
    if seconds.is_nan() {
        return Err(raise(
            ExceptionKind::ValueError,
            "Invalid value NaN (not a number)",
        ));
    }
    let floor = crate::libm::floor(seconds);
    #[allow(
        clippy::cast_precision_loss,
        reason = "the limits are compared as floats, as CPython compares them"
    )]
    if !(i64::MIN as f64..i64::MAX as f64).contains(&floor) {
        return Err(raise(
            ExceptionKind::OverflowError,
            "timestamp out of range for platform time_t",
        ));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the value is within the range of i64, checked above"
    )]
    let time = floor as i64;
    let mut tm = Tm::default();
    // SAFETY: both are valid places, and the C library writes only `tm`.
    let done = unsafe {
        if local {
            tzset();
            localtime_r(&raw const time, &raw mut tm)
        } else {
            gmtime_r(&raw const time, &raw mut tm)
        }
    };
    if done.is_null() {
        let errno = crate::libc::errno();
        // SAFETY: an exception without a file name.
        return Err(unsafe { crate::text_file::os_error(errno, core::ptr::null()) });
    }
    Ok(tm)
}

/// Returns a new list of `int` items of `values`.
pub(super) fn int_list(values: &[i64]) -> *mut ListObject {
    let list = crate::list::new_list(
        ItemType::of(ItemKind::Int as u32, core::ptr::null()),
        values.len(),
    );
    for value in values {
        let word = crate::int::value::Integer::from_i128(i128::from(*value)).into_word();
        // SAFETY: the list has room for each item, which it takes with a reference of its own.
        unsafe {
            crate::list::push_retained(list, word.cast_unsigned());
            crate::refcount::typy_rt_int_decrement(word);
        }
    }
    list
}

/// Returns the broken-down time of `seconds` as a new list of ten `int`s, in local time when
/// `local` is true and in UTC otherwise, as `time.localtime` and `time.gmtime` read it.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_broken_down(
    seconds: f64,
    local: bool,
) -> Raising<*mut ListObject> {
    match broken(seconds, local) {
        Ok(tm) => Raising::ok(int_list(&[
            i64::from(tm.year) + 1900,
            i64::from(tm.month) + 1,
            i64::from(tm.day),
            i64::from(tm.hour),
            i64::from(tm.minute),
            i64::from(tm.second),
            (i64::from(tm.weekday) + 6) % 7,
            i64::from(tm.yearday) + 1,
            i64::from(tm.daylight),
            tm.offset,
        ])),
        Err(exception) => Raising::error(core::ptr::null_mut(), exception),
    }
}

/// Returns the name of the time zone of `seconds`, in local time when `local` is true, such
/// as `IST`, and in UTC otherwise, as the C library names it, such as `GMT`.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_zone_of(seconds: f64, local: bool) -> Raising<*mut StrObject> {
    match broken(seconds, local) {
        Ok(tm) => Raising::ok(zone_text(tm.zone)),
        Err(exception) => Raising::error(core::ptr::null_mut(), exception),
    }
}

/// Returns the zone name the C library gives, or an empty `str` for none.
fn zone_text(zone: *const c_char) -> *mut StrObject {
    if zone.is_null() {
        return crate::string::empty();
    }
    // SAFETY: the C library gives a string ended by a zero byte.
    text_from(unsafe { core::ffi::CStr::from_ptr(zone) }.to_bytes())
}

/// Returns a new `str` of the bytes the C library wrote, read as UTF-8, a byte that is not
/// becoming U+FFFD.
pub(super) fn text_from(bytes: &[u8]) -> *mut StrObject {
    if let Ok(text) = core::str::from_utf8(bytes) {
        return crate::string::from_str(text);
    }
    let mut buffer = crate::byte_buffer::ByteBuffer::new();
    for chunk in bytes.utf8_chunks() {
        buffer.extend(chunk.valid().as_bytes());
        if !chunk.invalid().is_empty() {
            buffer.extend("\u{fffd}".as_bytes());
        }
    }
    let made = crate::string::from_str(core::str::from_utf8(buffer.bytes()).unwrap_or_default());
    buffer.discard();
    made
}

/// Returns the first nine `int` items of `fields`, clamped to `i64`.
///
/// # Safety
///
/// `fields` points to a live list of `int` items.
unsafe fn values(fields: *const ListObject) -> [i64; 9] {
    let mut found = [0; 9];
    // SAFETY: the caller's guarantee; each index is below the length.
    unsafe {
        for (index, place) in found.iter_mut().enumerate().take((*fields).length) {
            *place = crate::slice::clamped((*fields).item(index).cast_signed());
        }
    }
    found
}

/// Returns the `struct tm` of the nine fields of a time tuple, as CPython's `gettmarg` makes
/// it; `None` for a value past a C `int`.
fn tm_of(fields: &[i64]) -> Option<Tm> {
    let field = |index: usize, shift: i64| {
        fields
            .get(index)
            .and_then(|value| i32::try_from(value.checked_add(shift)?).ok())
    };
    Some(Tm {
        year: field(0, -1900)?,
        month: field(1, -1)?,
        day: field(2, 0)?,
        hour: field(3, 0)?,
        minute: field(4, 0)?,
        second: field(5, 0)?,
        weekday: (field(6, 1)?) % 7,
        yearday: field(7, -1)?,
        daylight: field(8, 0)?,
        ..Tm::default()
    })
}

/// Returns `time.mktime` of the nine fields of a time tuple, in local time, or CPython's
/// `OverflowError: mktime argument out of range`.
///
/// # Safety
///
/// `fields` points to a live list of nine `int` items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_mktime(fields: *const ListObject) -> RaisingFloat {
    let refused = || {
        Raising::error(
            0.0,
            raise(ExceptionKind::OverflowError, "mktime argument out of range"),
        )
        .into()
    };
    // SAFETY: the caller's guarantee.
    let Some(mut tm) = tm_of(&unsafe { values(fields) }) else {
        return refused();
    };
    // A weekday of -1 left as it is says `mktime` failed, as CPython tells it.
    tm.weekday = -1;
    // SAFETY: `tm` is a valid `struct tm`.
    let time = unsafe {
        tzset();
        mktime(&raw mut tm)
    };
    if time == -1 && tm.weekday == -1 {
        return refused();
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "CPython gives the time as a float"
    )]
    Raising::ok(time as f64).into()
}

/// Returns `time.strftime(format, fields)` of the nine fields, the zone and its offset of a
/// time tuple, with CPython's `ValueError` for a field out of range.
///
/// # Safety
///
/// `format` and `zone` point to live `str`s, and `fields` to a live list of nine `int`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_strftime(
    format: *const StrObject,
    fields: *const ListObject,
    zone: *const StrObject,
    offset: i64,
) -> Raising<*mut StrObject> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee.
    let Some(mut tm) = tm_of(&unsafe { values(fields) }) else {
        return Raising::error(
            failed,
            raise(
                ExceptionKind::OverflowError,
                "signed integer is greater than maximum",
            ),
        );
    };
    if let Err(message) = checked(&mut tm) {
        return Raising::error(failed, raise(ExceptionKind::ValueError, message));
    }
    // SAFETY: the caller's guarantee.
    let (format, zone) = unsafe { (utf8(format), utf8(zone)) };
    if format.bytes()[..format.bytes().len() - 1].contains(&0) {
        format.discard();
        zone.discard();
        return Raising::error(
            failed,
            raise(ExceptionKind::ValueError, "embedded null character"),
        );
    }
    tm.zone = zone.bytes().as_ptr().cast();
    tm.offset = crate::slice::clamped(offset);
    let length = format.bytes().len() - 1;
    let mut size = 1024;
    let made = loop {
        let buffer = crate::allocator::allocate(size);
        // SAFETY: the buffer holds `size` bytes, the format ends with a zero byte, and `tm`
        // points to the zone, which outlives the call.
        let written =
            unsafe { strftime(buffer, size, format.bytes().as_ptr().cast(), &raw const tm) };
        if written > 0 || size >= 256 * length.max(1) {
            // SAFETY: `strftime` wrote `written` bytes.
            let made = text_from(unsafe { core::slice::from_raw_parts(buffer, written) });
            crate::allocator::free(buffer);
            break made;
        }
        crate::allocator::free(buffer);
        size *= 2;
    };
    format.discard();
    zone.discard();
    Raising::ok(made)
}

/// Returns the UTF-8 bytes of a `str` and a zero byte after them, in a buffer the caller
/// discards.
///
/// # Safety
///
/// `text` points to a live `str`.
unsafe fn utf8(text: *const StrObject) -> crate::byte_buffer::ByteBuffer {
    let mut buffer = crate::byte_buffer::ByteBuffer::new();
    // SAFETY: the caller's guarantee.
    unsafe {
        for index in 0..crate::string::length(text) {
            let point =
                char::from_u32(crate::string::code_point(text, index)).unwrap_or('\u{fffd}');
            buffer.extend(point.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    buffer.extend(&[0]);
    buffer
}

/// Checks the fields of `tm` as CPython's `strftime` does, taking 0 for the lowest valid
/// month, day of the month and day of the year, and bringing the daylight flag into -1 to 1.
fn checked(tm: &mut Tm) -> Result<(), &'static str> {
    if tm.month == -1 {
        tm.month = 0;
    } else if !(0..=11).contains(&tm.month) {
        return Err("month out of range");
    }
    if tm.day == 0 {
        tm.day = 1;
    } else if !(0..=31).contains(&tm.day) {
        return Err("day of month out of range");
    }
    if !(0..=23).contains(&tm.hour) {
        return Err("hour out of range");
    }
    if !(0..=59).contains(&tm.minute) {
        return Err("minute out of range");
    }
    if !(0..=61).contains(&tm.second) {
        return Err("seconds out of range");
    }
    if tm.weekday < 0 {
        return Err("day of week out of range");
    }
    if tm.yearday == -1 {
        tm.yearday = 0;
    } else if !(0..=365).contains(&tm.yearday) {
        return Err("day of year out of range");
    }
    tm.daylight = tm.daylight.clamp(-1, 1);
    Ok(())
}

/// Returns the offsets of the local time zone in January and in July of this year, as
/// CPython's `init_timezone` finds them, with the zones' names when `named` is true.
fn zones(named: bool) -> [(i64, *mut StrObject); 2] {
    // A year of 365 days and 6 hours, so the two times stay in the same months.
    const YEAR: i64 = (365 * 24 + 6) * 3600;
    // SAFETY: `time` takes a null place.
    let now = unsafe { time(core::ptr::null_mut()) };
    let january = now / YEAR * YEAR;
    let zone = |at: i64| {
        let mut tm = Tm::default();
        // SAFETY: both are valid places.
        unsafe {
            tzset();
            localtime_r(&raw const at, &raw mut tm);
        }
        let name = if named {
            zone_text(tm.zone)
        } else {
            core::ptr::null_mut()
        };
        (-tm.offset, name)
    };
    [zone(january), zone(january + YEAR / 2)]
}

/// Returns `time.timezone`, `time.altzone` and `time.daylight` as a new list of `int`s.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_zone_info() -> *mut ListObject {
    let [(january, _), (july, _)] = zones(false);
    // The southern hemisphere has daylight saving time in January.
    let (standard, daylight) = if january < july {
        (july, january)
    } else {
        (january, july)
    };
    int_list(&[standard, daylight, i64::from(january != july)])
}

/// Returns `time.tzname` as a new list of two `str`s: the standard zone, then the daylight
/// saving zone.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_zone_names() -> *mut ListObject {
    let [(january, january_name), (july, july_name)] = zones(true);
    let (standard, daylight) = if january < july {
        (july_name, january_name)
    } else {
        (january_name, july_name)
    };
    let open = ItemType::of(ItemKind::Object as u32, core::ptr::null());
    let list = crate::list::new_list(open, 2);
    for text in [standard, daylight] {
        // SAFETY: the list has room for both, and keeps a reference of its own to each.
        unsafe {
            crate::list::push_retained(list, text.expose_provenance() as u64);
            crate::refcount::typy_rt_decrement(text.cast());
        }
    }
    list
}
