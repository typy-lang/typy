//! Keeps what each CPython oracle showed for a test, so the passes of one gate and later gates
//! run CPython once for each test's text and each interpreter (NFR-10).
//!
//! An entry is found by the SHA-256 of the cache format, the interpreter's `sys.version`, the
//! test's floor and the names and texts of the test's files, so a change to any of them, or a
//! new build of CPython, misses. It holds the observation after the test directory's prefix is
//! removed, which no path of the checkout is part of. A run that could not be observed is not
//! kept.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use camino::{Utf8Path, Utf8PathBuf};
use sha2::{Digest, Sha256};
use typy_source::PythonFloor;

use crate::observation::Observation;

/// The format of an entry; a change to how the oracles run or what an entry holds changes it.
const FORMAT: &str = "typy-oracle-cache 1: -E -s -B -X utf8 -W ignore::SyntaxWarning";

/// Returns the directory the cache is kept in: under `TYPY_CACHE_DIR`, which CI sets to a
/// directory it keeps between runs, or else under the build directory Cargo uses; `None` when
/// neither is set, which keeps nothing.
fn directory() -> Option<Utf8PathBuf> {
    let root = std::env::var("TYPY_CACHE_DIR")
        .or_else(|_| std::env::var("CARGO_TARGET_DIR"))
        .ok()?;
    Some(Utf8PathBuf::from(root).join("oracle-cache"))
}

/// Returns the `sys.version` of the interpreter `program`, asked once for each, or `None` when
/// it does not run.
fn interpreter_version(program: &str) -> Option<String> {
    static KNOWN: OnceLock<Mutex<BTreeMap<String, Option<String>>>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(found) = known.lock().ok()?.get(program) {
        return found.clone();
    }
    let version = Command::new(program)
        .args(["-E", "-s", "-c", "import sys; print(sys.version)"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok());
    known
        .lock()
        .ok()?
        .insert(program.to_owned(), version.clone());
    version
}

/// Returns the key of the run of `file` by the interpreter `program` for the floor `floor`.
fn key(file: &Utf8Path, program: &str, floor: PythonFloor) -> Option<String> {
    let version = interpreter_version(program)?;
    let mut hasher = Sha256::new();
    for part in [FORMAT, program, &version, floor.as_str()] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    for (name, text) in files_of(file)? {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(&text);
        hasher.update([0]);
    }
    let mut written = String::new();
    for byte in hasher.finalize() {
        let _ = write!(written, "{byte:02x}");
    }
    Some(written)
}

/// Returns the name and text of each file of the test whose program is `file`: the file
/// alone, or each file of a test of several modules, by name.
fn files_of(file: &Utf8Path) -> Option<Vec<(String, Vec<u8>)>> {
    let parent = file.parent()?;
    let several =
        file.file_name() == Some("main.py") && crate::test_case::is_case_directory(parent);
    if !several {
        return Some(vec![(
            file.file_name()?.to_owned(),
            std::fs::read(file).ok()?,
        )]);
    }
    let mut found = Vec::new();
    for entry in parent.read_dir_utf8().ok()? {
        let path = entry.ok()?.into_path();
        if path.is_file() {
            found.push((path.file_name()?.to_owned(), std::fs::read(&path).ok()?));
        }
    }
    found.sort();
    Some(found)
}

/// Returns what the run of `file` by `program` showed, from the cache or from `run`, which
/// runs it; a new observation is kept.
pub(crate) fn observed(
    file: &Utf8Path,
    (program, floor): (&str, PythonFloor),
    run: impl FnOnce() -> Result<Observation, String>,
) -> Result<Observation, String> {
    let entry = directory().zip(key(file, program, floor));
    if let Some((directory, key)) = &entry
        && let Some(kept) = read(&directory.join(key))
    {
        return Ok(kept);
    }
    let observed = run()?;
    if let Some((directory, key)) = entry {
        write(&directory, &key, &observed);
    }
    Ok(observed)
}

/// Returns the observation kept at `path`: the status, or `-` for a signal, on the first line,
/// the last line of standard error on the second, and standard output after them.
fn read(path: &Utf8Path) -> Option<Observation> {
    let text = std::fs::read_to_string(path).ok()?;
    let (status, rest) = text.split_once('\n')?;
    let (last_error_line, stdout) = rest.split_once('\n')?;
    let status = if status == "-" {
        None
    } else {
        Some(status.parse().ok()?)
    };
    Some(Observation {
        stdout: stdout.to_owned(),
        status,
        last_error_line: last_error_line.to_owned(),
    })
}

/// Keeps `observed` as the entry `key` in `directory`, written whole before it is named, so a
/// reader never finds half of one; a failure to write keeps nothing.
fn write(directory: &Utf8Path, key: &str, observed: &Observation) {
    if std::fs::create_dir_all(directory).is_err() {
        return;
    }
    let status = observed
        .status
        .map_or_else(|| "-".to_owned(), |status| status.to_string());
    let text = format!(
        "{status}\n{}\n{}",
        observed.last_error_line, observed.stdout
    );
    let Ok(mut partial) = tempfile::NamedTempFile::new_in(directory) else {
        return;
    };
    if std::io::Write::write_all(&mut partial, text.as_bytes()).is_ok() {
        let _ = partial.persist(directory.join(key));
    }
}

#[cfg(test)]
mod tests;
