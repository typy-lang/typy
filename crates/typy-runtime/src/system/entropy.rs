//! The system's randomness, which `random` seeds itself from, as `os.urandom` gives it, and
//! the SHA-512 digest `random.seed` takes of text and bytes (LIB-30).

use crate::Raising;
use crate::exception::{ExceptionKind, raise};
use crate::string::StrObject;

unsafe extern "C" {
    #[cfg(target_os = "linux")]
    fn getrandom(buffer: *mut u8, length: usize, flags: u32) -> isize;
    #[cfg(target_os = "macos")]
    fn getentropy(buffer: *mut u8, length: usize) -> i32;
}

/// Fills `buffer` with random bytes of the system, or gives the error number.
fn fill(buffer: &mut [u8]) -> Result<(), i32> {
    let mut filled = 0;
    while filled < buffer.len() {
        let rest = &mut buffer[filled..];
        #[cfg(target_os = "linux")]
        // SAFETY: `rest` is valid for its length.
        let got = unsafe { getrandom(rest.as_mut_ptr(), rest.len(), 0) };
        #[cfg(target_os = "macos")]
        // SAFETY: `rest` is valid for its length; `getentropy` takes at most 256 bytes.
        let got = {
            let length = rest.len().min(256);
            if unsafe { getentropy(rest.as_mut_ptr(), length) } == 0 {
                isize::try_from(length).unwrap_or(0)
            } else {
                -1
            }
        };
        if let Ok(count) = usize::try_from(got) {
            filled += count;
            continue;
        }
        let errno = crate::libc::errno();
        if errno != crate::libc::EINTR {
            return Err(errno);
        }
    }
    Ok(())
}

/// Returns `count`, an `int` word, random bytes of the system, as `os.urandom` does; a
/// negative count raises `ValueError`.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_urandom(count: i64) -> Raising<*mut StrObject> {
    let failed = core::ptr::null_mut();
    let Ok(count) = usize::try_from(crate::slice::clamped(count)) else {
        return Raising::error(
            failed,
            raise(ExceptionKind::ValueError, "negative argument not allowed"),
        );
    };
    let made = crate::bytes::new_bytes(count);
    // SAFETY: a new `bytes` holds `count` bytes after its fixed part.
    let buffer =
        unsafe { core::slice::from_raw_parts_mut(crate::string::latin1_data(made), count) };
    match fill(buffer) {
        Ok(()) => Raising::ok(made),
        Err(errno) => {
            // SAFETY: the bytes are new and owned here; the exception has no file name.
            unsafe {
                crate::refcount::typy_rt_decrement(made.cast());
                Raising::error(failed, crate::text_file::os_error(errno, core::ptr::null()))
            }
        }
    }
}

/// Returns the SHA-512 digest of `data`, a `bytes`, as a new `bytes` of 64 bytes.
///
/// # Safety
///
/// `data` points to a live `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_sha512(data: *const StrObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee; a `bytes` holds one byte per code point after its
    // fixed part.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            crate::string::latin1_data(data),
            crate::string::length(data),
        )
    };
    crate::bytes::from_slice(&super::sha512::digest(bytes))
}
