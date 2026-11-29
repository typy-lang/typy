//! Tests of the directory functions of `_typy` against the file system the tests run on.

use super::{
    typy_rt_system_listdir, typy_rt_system_mkdir, typy_rt_system_rename, typy_rt_system_rmdir,
    typy_rt_system_touch, typy_rt_system_unlink,
};
use crate::string::{StrObject, from_str};
use crate::word::{inline, inline_value};

/// A directory of its own for a test, removed at the end.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("typy-entries-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Calls `entry` with a new `str` of `path`, released after, and returns the error number
/// it gives.
fn errno_of(path: &str, entry: impl FnOnce(*const StrObject) -> crate::Raising<i64>) -> i64 {
    let made = from_str(path);
    let result = entry(made);
    // SAFETY: the string is owned here.
    unsafe { crate::refcount::typy_rt_decrement(made.cast()) };
    assert!(result.exception.is_null());
    inline_value(result.value)
}

/// Returns the error number `mkdir` gives.
fn mkdir(path: &str, mode: i64) -> i64 {
    let mode = inline(mode).unwrap();
    // SAFETY: `errno_of` passes a live `str`.
    errno_of(path, |made| unsafe { typy_rt_system_mkdir(made, mode) })
}

/// Returns the error number `touch` gives.
fn touch(path: &str, exist_ok: bool) -> i64 {
    let mode = inline(0o644).unwrap();
    // SAFETY: `errno_of` passes a live `str`.
    errno_of(path, |made| unsafe {
        typy_rt_system_touch(made, mode, exist_ok)
    })
}

/// Returns the error number `unlink` gives.
fn unlink(path: &str) -> i64 {
    // SAFETY: `errno_of` passes a live `str`.
    errno_of(path, |made| unsafe { typy_rt_system_unlink(made) })
}

/// Returns the error number `rmdir` gives.
fn rmdir(path: &str) -> i64 {
    // SAFETY: `errno_of` passes a live `str`.
    errno_of(path, |made| unsafe { typy_rt_system_rmdir(made) })
}

/// Returns the error number `rename` gives.
fn rename(source: &str, target: &str) -> i64 {
    let to = from_str(target);
    // SAFETY: `errno_of` passes a live `str`, and the target is live until released below.
    let errno = errno_of(source, |made| unsafe { typy_rt_system_rename(made, to) });
    // SAFETY: the target is owned here.
    unsafe { crate::refcount::typy_rt_decrement(to.cast()) };
    errno
}

/// Returns the names `listdir` gives for `path`, sorted, or the class of what it raised.
fn listed(path: &str) -> Result<Vec<String>, String> {
    let made = from_str(path);
    // SAFETY: the string is live for the call and released once after it.
    let result = unsafe {
        let result = typy_rt_system_listdir(made);
        crate::refcount::typy_rt_decrement(made.cast());
        result
    };
    if result.value.is_null() {
        // SAFETY: the exception is live and owned here.
        let name = unsafe {
            let name = (*result.exception).class().name().to_owned();
            crate::refcount::typy_rt_decrement(result.exception.cast());
            name
        };
        return Err(name);
    }
    let list = result.value;
    // SAFETY: the list is live, owned here, and of `bytes` items.
    let mut names: Vec<String> = unsafe {
        let found = (0..(*list).length)
            .map(|index| {
                let item = core::ptr::with_exposed_provenance::<StrObject>(
                    usize::try_from((*list).item(index)).unwrap(),
                );
                (0..crate::string::length(item))
                    .map(|at| char::from_u32(crate::string::code_point(item, at)).unwrap())
                    .collect()
            })
            .collect();
        crate::refcount::typy_rt_decrement(list.cast());
        found
    };
    names.sort();
    Ok(names)
}

#[test]
#[cfg_attr(miri, ignore = "Miri does not open files without disabling isolation")]
fn lib_35_entries_are_made_listed_renamed_and_removed() {
    let scratch = Scratch::new("cycle");
    assert_eq!(mkdir(&scratch.path("sub"), 0o755), 0);
    assert_eq!(mkdir(&scratch.path("sub"), 0o755), 17);
    assert_eq!(touch(&scratch.path("a.txt"), true), 0);
    assert_eq!(touch(&scratch.path("a.txt"), false), 17);
    assert_eq!(touch(&scratch.path("a.txt"), true), 0);
    assert_eq!(
        listed(scratch.0.to_str().unwrap()),
        Ok(vec!["a.txt".to_owned(), "sub".to_owned()])
    );
    assert_eq!(rename(&scratch.path("a.txt"), &scratch.path("b.txt")), 0);
    assert_eq!(unlink(&scratch.path("b.txt")), 0);
    assert_eq!(unlink(&scratch.path("b.txt")), 2);
    assert_eq!(rmdir(&scratch.path("sub")), 0);
    assert_eq!(listed(scratch.0.to_str().unwrap()), Ok(Vec::new()));
    assert_eq!(
        listed(&scratch.path("none")),
        Err("FileNotFoundError".to_owned())
    );
}

/// Returns the class of the exception `raised` holds, which it releases.
fn raised(raised: *mut crate::exception::ExceptionObject) -> String {
    assert!(!raised.is_null());
    // SAFETY: the exception is live and owned here.
    unsafe {
        let name = (*raised).class().name().to_owned();
        crate::refcount::typy_rt_decrement(raised.cast());
        name
    }
}

#[test]
fn lib_35_a_null_byte_in_a_path_raises_value_error() {
    let bad = from_str("a\0b");
    let good = from_str("a");
    // SAFETY: both strings are live for the calls and released once after them.
    let (unlinked, renamed) = unsafe {
        let unlinked = typy_rt_system_unlink(bad);
        let renamed = typy_rt_system_rename(good, bad);
        crate::refcount::typy_rt_decrement(bad.cast());
        crate::refcount::typy_rt_decrement(good.cast());
        (unlinked, renamed)
    };
    assert_eq!(raised(unlinked.exception), "ValueError");
    assert_eq!(raised(renamed.exception), "ValueError");
    assert_eq!(listed("a\0b"), Err("ValueError".to_owned()));
}
