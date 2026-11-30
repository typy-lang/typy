//! Tests of the functions of `_typy`, against CPython's `time`, `os.urandom` and
//! `hashlib.sha512`.

use super::calendar::{
    text_from, typy_rt_system_broken_down, typy_rt_system_mktime, typy_rt_system_strftime,
    typy_rt_system_zone_info, typy_rt_system_zone_names, typy_rt_system_zone_of,
};
use super::clock::{typy_rt_system_clock, typy_rt_system_clock_ns, typy_rt_system_sleep};
use super::entropy::{typy_rt_system_sha512, typy_rt_system_urandom};
use core::fmt::Write;

use crate::list::ListObject;
use crate::string::StrObject;
use crate::word::{inline, inline_value};

fn word(value: i64) -> i64 {
    inline(value).unwrap()
}

/// Returns the `int` items of a list, which it releases.
fn items(list: *mut ListObject) -> Vec<i64> {
    // SAFETY: the list is live, owned here, and of inline `int` items.
    unsafe {
        let found = (0..(*list).length)
            .map(|index| inline_value((*list).item(index).cast_signed()))
            .collect();
        crate::refcount::typy_rt_decrement(list.cast());
        found
    }
}

/// Returns the text of a `str` or the bytes of a `bytes` as code points, and releases it.
fn points(text: *mut StrObject) -> Vec<u32> {
    // SAFETY: the object is live and owned here.
    unsafe {
        let found = (0..crate::string::length(text))
            .map(|index| crate::string::code_point(text, index))
            .collect();
        crate::refcount::typy_rt_decrement(text.cast());
        found
    }
}

/// Returns the text of a `str`, which it releases.
fn text(value: *mut StrObject) -> String {
    points(value)
        .into_iter()
        .map(|point| char::from_u32(point).unwrap())
        .collect()
}

/// Returns a list of the `int` items `values`.
fn fields(values: &[i64]) -> *mut ListObject {
    let list = crate::list::typy_rt_list_new(word(crate::list::ItemKind::Int as i64), word(0), 0);
    for value in values {
        // SAFETY: the list is live, and the item an inline `int`.
        unsafe { crate::list::typy_rt_list_append(list, word(*value).cast_unsigned()) };
    }
    list
}

#[test]
fn lib_30_sha512_gives_the_digest_of_fips_180_4() {
    let digest = |data: &[u8]| {
        // SAFETY: the bytes are live.
        let made = unsafe { typy_rt_system_sha512(crate::bytes::from_slice(data)) };
        points(made)
            .into_iter()
            .fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").unwrap();
                hex
            })
    };
    assert_eq!(
        digest(b"abc"),
        "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
         2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
    );
    assert_eq!(&digest(b"")[..16], "cf83e1357eefb8bd");
    // A message that fills a block with its padding.
    assert_eq!(&digest(&[b'a'; 112])[..16], "c01d080efd492776");
}

#[test]
fn lib_30_urandom_gives_bytes_and_refuses_a_negative_count() {
    assert_eq!(points(typy_rt_system_urandom(word(16)).value).len(), 16);
    assert_eq!(points(typy_rt_system_urandom(word(0)).value).len(), 0);
    let refused = typy_rt_system_urandom(word(-1));
    assert!(refused.value.is_null());
    // SAFETY: the exception is owned here.
    unsafe { crate::refcount::typy_rt_decrement(refused.exception.cast()) };
}

#[test]
#[cfg_attr(
    miri,
    ignore = "Miri does not read the real-time clock without disabling isolation"
)]
fn lib_30_clocks_move_forward_and_sleep_refuses_a_negative_time() {
    let (first, later) = (typy_rt_system_clock(word(1)), typy_rt_system_clock(word(1)));
    assert!(later >= first);
    assert!(typy_rt_system_clock(word(0)) > 1.7e9);
    assert!(inline_value(typy_rt_system_clock_ns(word(2))) >= 0);
    assert!(typy_rt_system_sleep(0.0).is_null());
    for (seconds, kind) in [
        (-1.0, "ValueError"),
        (f64::NAN, "ValueError"),
        (1e300, "OverflowError"),
    ] {
        let raised = typy_rt_system_sleep(seconds);
        // SAFETY: the exception is live and owned here.
        unsafe {
            assert_eq!((*raised).class().name(), kind);
            crate::refcount::typy_rt_decrement(raised.cast());
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_a_time_breaks_down_in_utc_and_formats_as_strftime_does() {
    assert_eq!(
        items(typy_rt_system_broken_down(86_400.5, false).value),
        [1970, 1, 2, 0, 0, 0, 4, 2, 0, 0]
    );
    for seconds in [f64::NAN, 1e300] {
        let refused = typy_rt_system_broken_down(seconds, false);
        // SAFETY: the exception is owned here.
        unsafe { crate::refcount::typy_rt_decrement(refused.exception.cast()) };
    }
    let date = fields(&[2024, 2, 29, 13, 5, 9, 3, 60, 0]);
    let (format, zone) = (
        crate::string::from_str("%Y-%m-%d %H:%M:%S %a %j %Z"),
        crate::string::from_str("UTC"),
    );
    // SAFETY: each object is live.
    unsafe {
        let made = typy_rt_system_strftime(format, date, zone, word(0)).value;
        assert_eq!(text(made), "2024-02-29 13:05:09 Thu 060 UTC");
        let bad = fields(&[2024, 13, 1, 0, 0, 0, 0, 1, 0]);
        let refused = typy_rt_system_strftime(format, bad, zone, word(0));
        crate::refcount::typy_rt_decrement(refused.exception.cast());
        let zeros = fields(&[2024, 0, 0, 0, 0, 0, 0, 0, 0]);
        let short = crate::string::from_str("%m %d %j");
        assert_eq!(
            text(typy_rt_system_strftime(short, zeros, zone, word(0)).value),
            "01 01 001"
        );
        let local = typy_rt_system_mktime(date);
        assert!(local.exception.is_null());
        let far = fields(&[i64::from(i32::MAX), 1, 1, 0, 0, 0, 0, 1, 0]);
        let refused = typy_rt_system_mktime(far);
        crate::refcount::typy_rt_decrement(refused.exception.cast());
        for object in [format, zone, short] {
            crate::refcount::typy_rt_decrement(object.cast());
        }
        for list in [date, bad, zeros, far] {
            crate::refcount::typy_rt_decrement(list.cast());
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_mktime_reads_back_the_local_time_one_second_before_the_epoch() {
    // `time.mktime(time.localtime(-1))` is -1.0, which the C library also gives for a
    // failure; the weekday it fills in tells the two apart.
    let local = items(typy_rt_system_broken_down(-1.0, true).value);
    let date = fields(&local[..9]);
    // SAFETY: the list is live, of nine `int` items, and owned here.
    unsafe {
        let read = typy_rt_system_mktime(date);
        assert!(read.exception.is_null());
        assert_eq!(read.bits, (-1.0_f64).to_bits());
        crate::refcount::typy_rt_decrement(date.cast());
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_the_time_zone_has_offsets_and_names() {
    let offsets = items(typy_rt_system_zone_info());
    assert_eq!(offsets.len(), 3);
    assert!(offsets[2] == 0 || offsets[2] == 1);
    let names = typy_rt_system_zone_names();
    // SAFETY: the list is live and owned here.
    unsafe {
        assert_eq!((*names).length, 2);
        crate::refcount::typy_rt_decrement(names.cast());
    }
}

/// Returns the name of the class of an exception, which it releases.
fn raised(exception: *mut crate::exception::ExceptionObject) -> String {
    assert!(!exception.is_null());
    // SAFETY: the exception is live and owned here.
    unsafe {
        let name = (*exception).class().name().to_owned();
        crate::refcount::typy_rt_decrement(exception.cast());
        name
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_a_zone_with_daylight_time_in_january_breaks_down_locally() {
    // A POSIX rule needs no zone files: ten hours east of UTC, eleven from October to
    // April, as in the southern hemisphere. Each test runs in a process of its own.
    // SAFETY: no other thread of this process reads the environment.
    unsafe { std::env::set_var("TZ", "AEST-10AEDT,M10.1.0,M4.1.0/3") };
    assert_eq!(items(typy_rt_system_zone_info()), [-36000, -39600, 1]);
    let names = typy_rt_system_zone_names();
    // SAFETY: the list is live and owned here, and holds two `str`s.
    unsafe {
        assert_eq!(text((*names).item(0) as *mut StrObject), "AEST");
        assert_eq!(text((*names).item(1) as *mut StrObject), "AEDT");
    }
    // The C library of macOS counts the rule's changes from 1970 only, so the first of
    // January 1970, inside a daylight period that began in 1969, is in standard time there;
    // January 2024 is in daylight time on both systems.
    assert_eq!(
        items(typy_rt_system_broken_down(1_705_276_800.0, true).value),
        [2024, 1, 15, 11, 0, 0, 0, 15, 1, 39600]
    );
    assert_eq!(text(typy_rt_system_zone_of(1.7e9, true).value), "AEDT");
    // The zone of UTC is named by the C library: `GMT` by glibc and `UTC` by macOS's.
    let utc = if cfg!(target_os = "macos") {
        "UTC"
    } else {
        "GMT"
    };
    assert_eq!(text(typy_rt_system_zone_of(0.0, false).value), utc);
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_a_time_past_the_calendar_of_the_c_library_is_refused() {
    assert_eq!(
        raised(typy_rt_system_broken_down(1e18, false).exception),
        "OSError"
    );
    assert_eq!(
        raised(typy_rt_system_zone_of(1e300, false).exception),
        "OverflowError"
    );
    // The first year whose `tm_year`, the year less 1900, a C `int` does not hold.
    let wide = i64::from(i32::MAX) + 1901;
    let past = fields(&[wide, 1, 1, 0, 0, 0, 0, 1, 0]);
    // December of the last year whose `tm_year` a C `int` holds, and one month more,
    // which `mktime` cannot carry into the year.
    let overflowing = fields(&[wide - 1, 13, 1, 0, 0, 0, 0, 1, 0]);
    // SAFETY: each list is live.
    unsafe {
        assert_eq!(
            raised(typy_rt_system_mktime(past).exception),
            "OverflowError"
        );
        assert_eq!(
            raised(typy_rt_system_mktime(overflowing).exception),
            "OverflowError"
        );
        let format = crate::string::from_str("%Y");
        let zone = crate::string::from_str("");
        let refused = typy_rt_system_strftime(format, past, zone, word(0));
        assert_eq!(raised(refused.exception), "OverflowError");
        for object in [format, zone] {
            crate::refcount::typy_rt_decrement(object.cast());
        }
        for list in [past, overflowing] {
            crate::refcount::typy_rt_decrement(list.cast());
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's calendar")]
fn lib_30_strftime_refuses_each_field_out_of_range_as_cpython_does() {
    let zone = crate::string::from_str("UTC");
    let format = crate::string::from_str("%Y");
    let cases: [([i64; 9], &str); 7] = [
        ([2024, 1, 32, 0, 0, 0, 0, 1, 0], "day of month"),
        ([2024, 1, 1, 24, 0, 0, 0, 1, 0], "hour"),
        ([2024, 1, 1, 0, 60, 0, 0, 1, 0], "minute"),
        ([2024, 1, 1, 0, 0, 62, 0, 1, 0], "seconds"),
        ([2024, 1, 1, 0, 0, 0, -2, 1, 0], "day of week"),
        ([2024, 1, 1, 0, 0, 0, 0, 367, 0], "day of year"),
        ([2024, 1, 1, 0, 0, 0, 0, 1, 0], ""),
    ];
    for (values, field) in cases {
        let list = fields(&values);
        // SAFETY: each object is live.
        let made = unsafe { typy_rt_system_strftime(format, list, zone, word(0)) };
        if field.is_empty() {
            assert_eq!(text(made.value), "2024");
        } else {
            assert_eq!(raised(made.exception), "ValueError", "{field}");
        }
        // SAFETY: the list is owned here.
        unsafe { crate::refcount::typy_rt_decrement(list.cast()) };
    }
    for object in [zone, format] {
        // SAFETY: each `str` is owned here.
        unsafe { crate::refcount::typy_rt_decrement(object.cast()) };
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call the C library's strftime")]
fn lib_30_strftime_grows_its_buffer_and_refuses_a_null_character() {
    let date = fields(&[2024, 2, 29, 13, 5, 9, 3, 60, 0]);
    let zone = crate::string::from_str("UTC");
    let long = crate::string::from_str(&"%Y".repeat(600));
    let empty = crate::string::from_str("");
    let nul = crate::string::from_str("%Y\0%m");
    // SAFETY: each object is live.
    unsafe {
        assert_eq!(
            text(typy_rt_system_strftime(long, date, zone, word(0)).value),
            "2024".repeat(600)
        );
        assert_eq!(
            text(typy_rt_system_strftime(empty, date, zone, word(0)).value),
            ""
        );
        let refused = typy_rt_system_strftime(nul, date, zone, word(0));
        assert_eq!(raised(refused.exception), "ValueError");
        for object in [zone, long, empty, nul] {
            crate::refcount::typy_rt_decrement(object.cast());
        }
        crate::refcount::typy_rt_decrement(date.cast());
    }
}

#[test]
fn lib_30_text_the_c_library_writes_keeps_a_stray_byte_as_a_replacement() {
    assert_eq!(text(text_from(b"a\xffb")), "a\u{fffd}b");
    assert_eq!(text(text_from(b"zone")), "zone");
}
