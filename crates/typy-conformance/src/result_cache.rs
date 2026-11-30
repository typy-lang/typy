//! Keeps the verdict of each accepted test that passed, found by everything the result follows
//! from, so a gate builds, links and runs again only a program whose generated code, runtime,
//! expected output or build changed (ADR-0177).
//!
//! An entry is found by the SHA-256 of the cache format, the target, the fingerprint of what
//! turns LLVM IR into a running program, what CPython showed, and the LLVM IR the compiler gives
//! the program before optimisation in each mode. The fingerprint covers the runtime archive,
//! the sources of the code generator, of the build and of the pipeline that drives them, the
//! lock file that pins LLVM, and the C compiler that links. The build is deterministic
//! (NFR-06), so the same inputs give the same executables, which show the same result. Only a
//! pass is kept, as an empty file. With `TYPY_RESULT_CACHE=off`, which a run that measures
//! coverage sets, nothing is kept or found.

use std::fmt::Write as _;
use std::process::Command;

use camino::{Utf8Path, Utf8PathBuf};
use sha2::{Digest, Sha256};

/// The format of a key; a change to what a key covers changes it.
const FORMAT: &str = "typy-result-cache 1";

/// The source directories of the stages after LLVM IR, from the workspace: the code
/// generator's optimisation and object writing, the build's link, and the pipeline that runs
/// them.
const LATER_STAGES: [&str; 3] = [
    "crates/typy-codegen/src",
    "crates/typy-build/src",
    "crates/typy-driver/src",
];

/// Returns the directory the cache is kept in, under `root`, the value of `TYPY_CACHE_DIR` or
/// else of `CARGO_TARGET_DIR`, or `None` when neither is set or `switch`, the value of
/// `TYPY_RESULT_CACHE`, is `off`.
#[must_use]
pub(crate) fn directory(target: Option<&str>, switch: Option<&str>) -> Option<Utf8PathBuf> {
    if switch == Some("off") {
        return None;
    }
    Some(Utf8PathBuf::from(target?).join("result-cache"))
}

/// Returns the key of a result that follows from `parts`, each kept apart from the next.
#[must_use]
pub(crate) fn key(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(FORMAT.as_bytes());
    for part in parts {
        hasher.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_le_bytes());
        hasher.update(part);
    }
    hex(&hasher.finalize())
}

/// Returns whether the result of `key` passed before.
#[must_use]
pub(crate) fn passed(directory: &Utf8Path, key: &str) -> bool {
    directory.join(key).is_file()
}

/// Keeps the pass of `key`; a cache that cannot be written keeps nothing, and the next run
/// builds the program again.
pub(crate) fn record(directory: &Utf8Path, key: &str) {
    if std::fs::create_dir_all(directory).is_ok() {
        let _ = std::fs::write(directory.join(key), []);
    }
}

/// Returns the fingerprint of what turns a program's LLVM IR into a running program: the
/// runtime archive `archive`, the sources of the stages after the IR under `workspace`, its
/// lock file, and the version of the C compiler `cc`; `None` when one cannot be read, which
/// keeps nothing.
#[must_use]
pub(crate) fn fingerprint(archive: &Utf8Path, workspace: &Utf8Path) -> Option<String> {
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(archive).ok()?);
    let mut files = Vec::new();
    for directory in LATER_STAGES {
        sources(&workspace.join(directory), &mut files).ok()?;
    }
    files.push(workspace.join("Cargo.lock"));
    files.sort();
    for file in files {
        hasher.update(file.as_str().as_bytes());
        hasher.update([0]);
        hasher.update(std::fs::read(&file).ok()?);
    }
    let linker = Command::new("cc").arg("--version").output().ok()?;
    hasher.update(linker.stdout);
    Some(hex(&hasher.finalize()))
}

/// Adds every file under `directory` to `files`.
fn sources(directory: &Utf8Path, files: &mut Vec<Utf8PathBuf>) -> std::io::Result<()> {
    for entry in directory.read_dir_utf8()? {
        let path = entry?.into_path();
        if path.is_dir() {
            sources(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    let mut written = String::new();
    for byte in bytes {
        let _ = write!(written, "{byte:02x}");
    }
    written
}

#[cfg(test)]
mod tests;
