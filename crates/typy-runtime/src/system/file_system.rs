//! The file system and the environment, which `os.path` reads through `_typy` (LIB-35): the
//! status of a path or a descriptor, the working directory, symbolic links, environment
//! variables and home directories. A path is a `str`, which the C library is given as
//! `os.fsencode` gives it; what the C library returns is `bytes`, which `os.path` decodes.

use crate::Raising;
use crate::list::{ItemKind, ItemType, ListObject};
use crate::string::StrObject;

/// Returns the bytes of `path` as the C library takes them, or the exception CPython raises
/// for a path with a zero byte or a surrogate `os.fsencode` cannot write.
///
/// # Safety
///
/// `path` points to a live `str`.
unsafe fn encoded(
    path: *const StrObject,
) -> Result<crate::byte_buffer::ByteBuffer, *mut crate::exception::ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe { crate::text_file::path_bytes(path) }
}

/// Returns the list `os.path` reads a status from: the thirteen fields of
/// `crate::libc::status`, or the error number alone.
fn status_list(status: Result<[i64; 13], i32>) -> *mut ListObject {
    match status {
        Ok(fields) => super::calendar::int_list(&fields),
        Err(errno) => super::calendar::int_list(&[i64::from(errno)]),
    }
}

/// Returns a new list of the `bytes` `value` gives, empty for `None`; the list takes over
/// the reference.
fn optional_bytes(value: Option<*mut StrObject>) -> *mut ListObject {
    let open = ItemType::of(ItemKind::Object as u32, core::ptr::null());
    let list = crate::list::new_list(open, usize::from(value.is_some()));
    if let Some(bytes) = value {
        // SAFETY: the list has room for the item and keeps a reference of its own to it.
        unsafe {
            crate::list::push_retained(list, bytes.expose_provenance() as u64);
            crate::refcount::typy_rt_decrement(bytes.cast());
        }
    }
    list
}

/// `stat(path: str, follow: bool) -> list[int]`: the status of the path, through a last
/// symbolic link when `follow` is true, or the error number alone.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_stat(
    path: *const StrObject,
    follow: bool,
) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee.
    let bytes = match unsafe { encoded(path) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(core::ptr::null_mut(), error),
    };
    let status = crate::libc::status(bytes.bytes(), follow);
    bytes.discard();
    Raising::ok(status_list(status))
}

/// `fstat(descriptor: int, named: bool) -> list[int]`: the status of an open descriptor, an
/// `int` word, or the error number alone; when `named` is true an error raises `OSError`
/// naming the descriptor, as `os.stat` of a descriptor does, where `os.fstat` names none.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_fstat(descriptor: i64, named: bool) -> Raising<*mut ListObject> {
    // A descriptor beyond `int` of C is none that is open.
    let narrow = i32::try_from(crate::slice::clamped(descriptor)).unwrap_or(-1);
    match crate::libc::descriptor_status(narrow) {
        Ok(fields) => Raising::ok(super::calendar::int_list(&fields)),
        Err(errno) if named => Raising::error(
            core::ptr::null_mut(),
            crate::text_file::os_error_of_descriptor(errno, narrow),
        ),
        Err(errno) => Raising::ok(super::calendar::int_list(&[i64::from(errno)])),
    }
}

/// `getcwd() -> bytes`: the working directory; an error raises `OSError` without a file
/// name, as `os.getcwd` does.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_getcwd() -> Raising<*mut StrObject> {
    match crate::libc::current_directory() {
        Ok(bytes) => Raising::ok(bytes),
        // SAFETY: an exception without a file name.
        Err(errno) => Raising::error(core::ptr::null_mut(), unsafe {
            crate::text_file::os_error(errno, core::ptr::null())
        }),
    }
}

/// `readlink(path: str) -> bytes`: the target of a symbolic link; an error raises `OSError`
/// with the path as its file name, as `os.readlink` does.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_readlink(
    path: *const StrObject,
) -> Raising<*mut StrObject> {
    // SAFETY: the caller's guarantee.
    let bytes = match unsafe { encoded(path) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(core::ptr::null_mut(), error),
    };
    let target = crate::libc::link_target(bytes.bytes());
    bytes.discard();
    match target {
        Ok(target) => Raising::ok(target),
        // SAFETY: the caller passes a live `str` as the file name.
        Err(errno) => Raising::error(core::ptr::null_mut(), unsafe {
            crate::text_file::os_error(errno, path)
        }),
    }
}

/// `strerror(errno: int) -> str`: the text of an error number, an `int` word, as
/// `os.strerror` gives it.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_system_strerror(errno: i64) -> *mut StrObject {
    crate::text_file::text_of(i32::try_from(crate::slice::clamped(errno)).unwrap_or(i32::MAX))
}

/// `getenv(name: str) -> list[bytes]`: the value of an environment variable, or nothing.
///
/// # Safety
///
/// `name` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_getenv(name: *const StrObject) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee.
    let bytes = match unsafe { encoded(name) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(core::ptr::null_mut(), error),
    };
    let value = crate::libc::environment(bytes.bytes());
    bytes.discard();
    Raising::ok(optional_bytes(value))
}

/// `home(user: str) -> list[bytes]`: the home directory of the named user, or of the user
/// the process runs as for an empty name, or nothing when there is no such user.
///
/// # Safety
///
/// `user` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_home(user: *const StrObject) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee.
    let bytes = match unsafe { encoded(user) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(core::ptr::null_mut(), error),
    };
    let home = crate::libc::home_directory(bytes.bytes());
    bytes.discard();
    Raising::ok(optional_bytes(home))
}

#[cfg(test)]
mod tests;
