//! The entries of directories, which `pathlib` reads and changes through `_typy`: listing a
//! directory, and making, removing and renaming its entries (LIB-35).

use core::ffi::c_char;

unsafe extern "C" {
    fn opendir(path: *const c_char) -> *mut core::ffi::c_void;
    fn readdir(directory: *mut core::ffi::c_void) -> *const u8;
    fn closedir(directory: *mut core::ffi::c_void) -> i32;
    fn mkdir(path: *const c_char, mode: u32) -> i32;
    fn rmdir(path: *const c_char) -> i32;
    fn unlink(path: *const c_char) -> i32;
    fn rename(source: *const c_char, target: *const c_char) -> i32;
    fn utimes(path: *const c_char, times: *const core::ffi::c_void) -> i32;
}

/// Returns the error number of a call that returned `result`, or 0 when it succeeded.
fn outcome(result: i32) -> i32 {
    if result == 0 { 0 } else { super::errno() }
}

/// Calls `each` with the name of each entry of the directory at the path, a string ended by
/// a zero byte, but `.` and `..`, in the order the system gives them; returns the error
/// number when the directory cannot be read.
pub(crate) fn list(path: &[u8], mut each: impl FnMut(&[u8])) -> Result<(), i32> {
    debug_assert_eq!(path.last(), Some(&0));
    // SAFETY: the path ends with a zero byte.
    let directory = unsafe { opendir(path.as_ptr().cast()) };
    if directory.is_null() {
        return Err(super::errno());
    }
    let failed = loop {
        // A null entry with `errno` unchanged ends the directory.
        // SAFETY: the address of the calling thread's `errno`.
        unsafe { *super::system::errno_address() = 0 };
        // SAFETY: the directory is open until it is closed below.
        let entry = unsafe { readdir(directory) };
        if entry.is_null() {
            break super::errno();
        }
        // SAFETY: an entry holds its name, ended by a zero byte, at the offset the system
        // lays it out at, and lives until the next call.
        let name = unsafe { super::c_bytes(entry.add(super::system::DIRENT_NAME).cast()) };
        if name != b"." && name != b".." {
            each(name);
        }
    };
    // SAFETY: the directory was opened above and is closed once.
    unsafe { closedir(directory) };
    if failed == 0 { Ok(()) } else { Err(failed) }
}

/// Makes the directory at the path with `mode`, less the umask; returns 0 or the error
/// number.
pub(crate) fn make_directory(path: &[u8], mode: u32) -> i32 {
    debug_assert_eq!(path.last(), Some(&0));
    // SAFETY: the path ends with a zero byte.
    outcome(unsafe { mkdir(path.as_ptr().cast(), mode) })
}

/// Removes the empty directory at the path; returns 0 or the error number.
pub(crate) fn remove_directory(path: &[u8]) -> i32 {
    debug_assert_eq!(path.last(), Some(&0));
    // SAFETY: the path ends with a zero byte.
    outcome(unsafe { rmdir(path.as_ptr().cast()) })
}

/// Removes the file or link at the path; returns 0 or the error number.
pub(crate) fn remove_file(path: &[u8]) -> i32 {
    debug_assert_eq!(path.last(), Some(&0));
    // SAFETY: the path ends with a zero byte.
    outcome(unsafe { unlink(path.as_ptr().cast()) })
}

/// Renames the entry at `source` to `target`, both strings ended by a zero byte, replacing
/// a file there; returns 0 or the error number.
pub(crate) fn rename_entry(source: &[u8], target: &[u8]) -> i32 {
    debug_assert_eq!(source.last(), Some(&0));
    debug_assert_eq!(target.last(), Some(&0));
    // SAFETY: both paths end with a zero byte.
    outcome(unsafe { rename(source.as_ptr().cast(), target.as_ptr().cast()) })
}

/// Sets the access and modification times of the entry at the path to now; returns 0 or the
/// error number.
pub(crate) fn touch_times(path: &[u8]) -> i32 {
    debug_assert_eq!(path.last(), Some(&0));
    // SAFETY: the path ends with a zero byte, and a null list of times means now.
    outcome(unsafe { utimes(path.as_ptr().cast(), core::ptr::null()) })
}

/// Creates the file at the path with `mode`, less the umask, and closes it; with `exclusive`
/// an existing file is the error `EEXIST`, as `os.open` with `O_EXCL` gives it. Returns 0 or
/// the error number.
pub(crate) fn create_file(path: &[u8], mode: u32, exclusive: bool) -> i32 {
    debug_assert_eq!(path.last(), Some(&0));
    let mut flags = super::O_CREAT | super::O_WRONLY | super::O_CLOEXEC;
    if exclusive {
        flags |= super::O_EXCL;
    }
    // SAFETY: the path ends with a zero byte, and the mode is the third argument `open`
    // reads when `O_CREAT` is set.
    let descriptor = unsafe { super::open_path(path.as_ptr().cast(), flags, mode) };
    if descriptor < 0 {
        return super::errno();
    }
    let _ = super::close(descriptor);
    0
}
