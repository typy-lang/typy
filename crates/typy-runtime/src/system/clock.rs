//! The clocks `time` reads, and `time.sleep` (LIB-30).

use crate::exception::{ExceptionKind, ExceptionObject, raise};

/// The seconds and nanoseconds `clock_gettime` and `nanosleep` take and give.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TimeSpec {
    seconds: i64,
    nanoseconds: i64,
}

unsafe extern "C" {
    fn clock_gettime(clock: i32, time: *mut TimeSpec) -> i32;
    fn nanosleep(wanted: *const TimeSpec, left: *mut TimeSpec) -> i32;
}

/// The clock IDs of the system for the clocks `_typy` numbers 0 to 3: the wall clock, the
/// monotonic clock, the process's CPU time and the thread's CPU time.
#[cfg(target_os = "linux")]
const CLOCKS: [i32; 4] = [0, 1, 2, 3];
#[cfg(target_os = "macos")]
const CLOCKS: [i32; 4] = [0, 6, 12, 16];

/// Returns the time of clock `which`, 0 to 3, as seconds and nanoseconds.
fn now(which: i64) -> TimeSpec {
    let index = usize::try_from(crate::word::inline_value(which)).unwrap_or(0);
    let clock = CLOCKS.get(index).copied().unwrap_or(CLOCKS[0]);
    let mut time = TimeSpec::default();
    // SAFETY: the clock is one the system has, and `time` is a valid place for its answer.
    unsafe { clock_gettime(clock, &raw mut time) };
    time
}

/// Returns the time of clock `which`, an `int` word of 0 to 3, in seconds as a `float`, as
/// `time.time`, `time.monotonic`, `time.process_time` and `time.thread_time` give it.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_clock(which: i64) -> f64 {
    let time = now(which);
    #[allow(
        clippy::cast_precision_loss,
        reason = "CPython gives the seconds as a float, rounded as this is"
    )]
    let seconds = time.seconds as f64 + time.nanoseconds as f64 * 1e-9;
    seconds
}

/// Returns the time of clock `which` in nanoseconds as an `int` word, as `time.time_ns`
/// and the other clocks' `_ns` functions give it.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_clock_ns(which: i64) -> i64 {
    let time = now(which);
    let total = i128::from(time.seconds) * 1_000_000_000 + i128::from(time.nanoseconds);
    crate::int::value::Integer::from_i128(total).into_word()
}

/// Waits `seconds`, again after a signal wakes it early, as `time.sleep` does; a negative
/// time raises `ValueError` and one past the system's clock `OverflowError`, as in CPython.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_sleep(seconds: f64) -> *mut ExceptionObject {
    if seconds.is_nan() {
        return raise(
            ExceptionKind::ValueError,
            "Invalid value NaN (not a number)",
        );
    }
    if seconds < 0.0 {
        return raise(
            ExceptionKind::ValueError,
            "sleep length must be non-negative",
        );
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "the limit is compared as a float, as CPython compares it"
    )]
    if seconds >= i64::MAX as f64 {
        return raise(
            ExceptionKind::OverflowError,
            "timestamp too large to convert to C _PyTime_t",
        );
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the seconds are below the largest i64, checked above"
    )]
    let whole = crate::libm::floor(seconds) as i64;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the fraction gives fewer than a billion nanoseconds"
    )]
    let nanoseconds =
        crate::libm::floor((seconds - crate::libm::floor(seconds)) * 1e9 + 0.5) as i64;
    let mut wanted = TimeSpec {
        seconds: whole,
        nanoseconds: nanoseconds.min(999_999_999),
    };
    loop {
        let mut left = TimeSpec::default();
        // SAFETY: both are valid places for a time.
        if unsafe { nanosleep(&raw const wanted, &raw mut left) } == 0 {
            return core::ptr::null_mut();
        }
        let errno = crate::libc::errno();
        if errno != crate::libc::EINTR {
            // SAFETY: an exception without a file name.
            return unsafe { crate::text_file::os_error(errno, core::ptr::null()) };
        }
        wanted = left;
    }
}
