//! The entries of directories, which `pathlib` lists, makes, removes and renames through
//! `_typy` (LIB-35). A path is a `str`, given to the C library as `os.fsencode` gives it; a
//! change gives its error number, 0 when it succeeded, from which `pathlib` raises the
//! `OSError` naming the paths as CPython does.

use crate::Raising;
use crate::list::{ItemKind, ItemType, ListObject};
use crate::string::StrObject;

/// Returns an error number as an `int` word.
fn number(errno: i32) -> i64 {
    crate::int::value::Integer::from_i128(i128::from(errno)).into_word()
}

/// Calls `change` with the bytes of `path`, and returns its error number as an `int` word,
/// or the exception CPython raises for a path with a zero byte.
///
/// # Safety
///
/// `path` points to a live `str`.
unsafe fn changed(path: *const StrObject, change: impl FnOnce(&[u8]) -> i32) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    match unsafe { crate::text_file::path_bytes(path) } {
        Ok(bytes) => {
            let errno = change(bytes.bytes());
            bytes.discard();
            Raising::ok(number(errno))
        }
        Err(error) => Raising::error(0, error),
    }
}

/// `listdir(path: str) -> list[bytes]`: the names of the entries of a directory, but `.`
/// and `..`; an error raises `OSError` naming the path, as `os.listdir` does.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_listdir(
    path: *const StrObject,
) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee.
    let bytes = match unsafe { crate::text_file::path_bytes(path) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(core::ptr::null_mut(), error),
    };
    let open = ItemType::of(ItemKind::Object as u32, core::ptr::null());
    let list = crate::list::new_list(open, 0);
    let listed = crate::libc::entries::list(bytes.bytes(), |name| {
        let made = crate::bytes::from_slice(name);
        // SAFETY: the list is live and grows to take the name, whose reference it takes over.
        unsafe { crate::list::typy_rt_list_append_moved(list, made.expose_provenance() as u64) };
    });
    bytes.discard();
    match listed {
        Ok(()) => Raising::ok(list),
        Err(errno) => {
            // SAFETY: the list is owned here.
            unsafe { crate::refcount::typy_rt_decrement(list.cast()) };
            // SAFETY: the caller passes a live `str` as the file name.
            let error = unsafe { crate::text_file::os_error(errno, path) };
            Raising::error(core::ptr::null_mut(), error)
        }
    }
}

/// `mkdir(path: str, mode: int) -> int`: makes a directory.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_mkdir(path: *const StrObject, mode: i64) -> Raising<i64> {
    let mode = u32::try_from(crate::slice::clamped(mode) & 0o7777).unwrap_or(0o777);
    // SAFETY: the caller's guarantee.
    unsafe {
        changed(path, |bytes| {
            crate::libc::entries::make_directory(bytes, mode)
        })
    }
}

/// `rmdir(path: str) -> int`: removes an empty directory.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_rmdir(path: *const StrObject) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    unsafe { changed(path, crate::libc::entries::remove_directory) }
}

/// `unlink(path: str) -> int`: removes a file or a link.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_unlink(path: *const StrObject) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    unsafe { changed(path, crate::libc::entries::remove_file) }
}

/// `rename(source: str, target: str) -> int`: renames an entry, replacing a file at the
/// target.
///
/// # Safety
///
/// `source` and `target` point to live `str`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_rename(
    source: *const StrObject,
    target: *const StrObject,
) -> Raising<i64> {
    // SAFETY: the caller's guarantee.
    let to = match unsafe { crate::text_file::path_bytes(target) } {
        Ok(bytes) => bytes,
        Err(error) => return Raising::error(0, error),
    };
    // SAFETY: the caller's guarantee.
    let result = unsafe {
        changed(source, |from| {
            crate::libc::entries::rename_entry(from, to.bytes())
        })
    };
    to.discard();
    result
}

/// `touch(path: str, mode: int, exist_ok: bool) -> int`: sets an existing file's times to
/// now when `exist_ok`, and otherwise creates the file, as `Path.touch` does.
///
/// # Safety
///
/// `path` points to a live `str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_system_touch(
    path: *const StrObject,
    mode: i64,
    exist_ok: bool,
) -> Raising<i64> {
    let mode = u32::try_from(crate::slice::clamped(mode) & 0o7777).unwrap_or(0o666);
    // SAFETY: the caller's guarantee.
    unsafe {
        changed(path, |bytes| {
            // A file that exists has its times set; any error there is left to the creation.
            if exist_ok && crate::libc::entries::touch_times(bytes) == 0 {
                return 0;
            }
            crate::libc::entries::create_file(bytes, mode, !exist_ok)
        })
    }
}

#[cfg(test)]
mod tests;
