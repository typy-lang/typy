//! Tests of the file system functions of `_typy` against the file system the tests run on.

use super::{
    typy_rt_system_fstat, typy_rt_system_getcwd, typy_rt_system_getenv, typy_rt_system_home,
    typy_rt_system_readlink, typy_rt_system_stat, typy_rt_system_strerror,
};
use crate::list::ListObject;
use crate::string::{StrObject, from_str};
use crate::word::{inline, inline_value};

/// A directory of its own for a test, removed at the end.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("typy-file-system-{name}-{}", std::process::id()));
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

/// Returns the `int` items of a list, which it releases.
fn ints(list: *mut ListObject) -> Vec<i64> {
    // SAFETY: the list is live, owned here, and of inline `int` items.
    unsafe {
        let found = (0..(*list).length)
            .map(|index| inline_value((*list).item(index).cast_signed()))
            .collect();
        crate::refcount::typy_rt_decrement(list.cast());
        found
    }
}

/// Returns the bytes of a `bytes`, which it releases.
fn bytes(data: *mut StrObject) -> Vec<u8> {
    // SAFETY: the object is live and owned here, one byte per code point.
    unsafe {
        let found = (0..crate::string::length(data))
            .map(|index| u8::try_from(crate::string::code_point(data, index)).unwrap())
            .collect();
        crate::refcount::typy_rt_decrement(data.cast());
        found
    }
}

/// Returns the `bytes` items of a list, which it releases.
fn byte_items(list: *mut ListObject) -> Vec<Vec<u8>> {
    // SAFETY: the list is live, owned here, and of `bytes` objects, each retained once more
    // before the list goes.
    unsafe {
        let found = (0..(*list).length)
            .map(|index| {
                let item = core::ptr::with_exposed_provenance_mut::<StrObject>(
                    usize::try_from((*list).item(index)).unwrap(),
                );
                crate::refcount::typy_rt_increment(item.cast());
                bytes(item)
            })
            .collect();
        crate::refcount::typy_rt_decrement(list.cast());
        found
    }
}

/// Calls `entry` with a new `str` of `text`, which it releases after.
fn with_text<T>(text: &str, entry: unsafe extern "C" fn(*const StrObject) -> T) -> T {
    let made = from_str(text);
    // SAFETY: the string is live for the call, and released once after it.
    unsafe {
        let result = entry(made);
        crate::refcount::typy_rt_decrement(made.cast());
        result
    }
}

/// Returns `stat(path, follow)` of `_typy`.
fn stat(path: &str, follow: bool) -> crate::Raising<*mut ListObject> {
    let made = from_str(path);
    // SAFETY: the string is live for the call, and released once after it.
    unsafe {
        let result = typy_rt_system_stat(made, follow);
        crate::refcount::typy_rt_decrement(made.cast());
        result
    }
}

/// Returns the class name of a raised exception, which it releases.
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
#[cfg_attr(miri, ignore = "Miri does not open files without disabling isolation")]
fn lib_35_stat_gives_the_fields_of_a_file_and_of_a_link() {
    let scratch = Scratch::new("stat");
    std::fs::write(scratch.0.join("data.txt"), b"12345").unwrap();
    std::os::unix::fs::symlink("data.txt", scratch.0.join("link")).unwrap();
    let file = ints(stat(&scratch.path("data.txt"), true).value);
    assert_eq!(file.len(), 13);
    assert_eq!(file[0] & 0o170_000, 0o100_000);
    assert_eq!(file[6], 5);
    let metadata = std::fs::metadata(scratch.0.join("data.txt")).unwrap();
    assert_eq!(
        file[1],
        i64::try_from(std::os::unix::fs::MetadataExt::ino(&metadata)).unwrap()
    );
    assert_eq!(file[9], std::os::unix::fs::MetadataExt::mtime(&metadata));
    let followed = ints(stat(&scratch.path("link"), true).value);
    assert_eq!(followed[1], file[1]);
    let link = ints(stat(&scratch.path("link"), false).value);
    assert_eq!(link[0] & 0o170_000, 0o120_000);
}

#[test]
#[cfg_attr(miri, ignore = "Miri does not open files without disabling isolation")]
fn lib_35_stat_of_a_missing_path_gives_its_error_number_and_a_null_byte_raises() {
    let scratch = Scratch::new("missing");
    let missing = ints(stat(&scratch.path("none"), true).value);
    assert_eq!(missing, [2]);
    let refused = stat("a\0b", true);
    assert!(refused.value.is_null());
    assert_eq!(raised(refused.exception), "ValueError");
}

#[test]
#[cfg_attr(miri, ignore = "Miri does not open files without disabling isolation")]
fn lib_35_fstat_names_the_descriptor_only_when_asked() {
    let open = typy_rt_system_fstat(inline(0).unwrap(), true);
    assert_eq!(ints(open.value).len(), 13);
    let unnamed = typy_rt_system_fstat(inline(9999).unwrap(), false);
    assert_eq!(ints(unnamed.value), [9]);
    let named = typy_rt_system_fstat(inline(9999).unwrap(), true);
    assert!(named.value.is_null());
    assert_eq!(raised(named.exception), "OSError");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "Miri does not read the working directory without disabling isolation"
)]
fn lib_35_the_working_directory_and_a_link_target_are_bytes() {
    let directory = bytes(typy_rt_system_getcwd().value);
    assert_eq!(
        directory,
        std::env::current_dir()
            .unwrap()
            .to_str()
            .unwrap()
            .as_bytes()
    );
    let scratch = Scratch::new("readlink");
    let long = "t".repeat(300);
    std::os::unix::fs::symlink(&long, scratch.0.join("far")).unwrap();
    let target = with_text(&scratch.path("far"), typy_rt_system_readlink);
    assert_eq!(bytes(target.value), long.as_bytes());
    std::fs::write(scratch.0.join("plain"), b"").unwrap();
    let refused = with_text(&scratch.path("plain"), typy_rt_system_readlink);
    assert!(refused.value.is_null());
    assert_eq!(raised(refused.exception), "OSError");
    let refused = with_text("a\0b", typy_rt_system_readlink);
    assert_eq!(raised(refused.exception), "ValueError");
}

#[test]
fn lib_35_strerror_gives_the_text_of_an_error_number() {
    let text = typy_rt_system_strerror(inline(2).unwrap());
    assert_eq!(bytes(text), b"No such file or directory");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "Miri hides the environment without disabling isolation"
)]
fn lib_35_getenv_and_home_give_a_value_or_nothing() {
    let path = byte_items(with_text("PATH", typy_rt_system_getenv).value);
    assert_eq!(path, [std::env::var("PATH").unwrap().into_bytes()]);
    let unset = byte_items(with_text("TYPY_SURELY_UNSET_VARIABLE", typy_rt_system_getenv).value);
    assert_eq!(unset, Vec::<Vec<u8>>::new());
    let refused = with_text("a\0b", typy_rt_system_getenv);
    assert_eq!(raised(refused.exception), "ValueError");
    let own = byte_items(with_text("", typy_rt_system_home).value);
    assert_eq!(own.len(), 1);
    let root = byte_items(with_text("root", typy_rt_system_home).value);
    let home: &[u8] = if cfg!(target_os = "macos") {
        b"/var/root"
    } else {
        b"/root"
    };
    assert_eq!(root, [home.to_vec()]);
    let nobody = byte_items(with_text("typy_no_such_user", typy_rt_system_home).value);
    assert_eq!(nobody, Vec::<Vec<u8>>::new());
    let refused = with_text("a\0b", typy_rt_system_home);
    assert_eq!(raised(refused.exception), "ValueError");
}
