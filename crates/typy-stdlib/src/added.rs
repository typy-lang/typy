//! The names and parameters a Python version after 3.12 adds to the modules TyPy writes in
//! Python, which a program reads only from the Python floor that adds them (LIB-32).

/// Each addition, by its module: a function or a class `name`, a member `Class.member`, a
/// parameter `function(parameter)` or `Class.method(parameter)`, or a parameter of a class's
/// constructor `Class(parameter)`, with the minor version of the Python 3 that adds it.
/// `scripts/check-stdlib-signatures.py` checks each against typeshed's stubs.
const ADDED: [(&str, &str, u8); 22] = [
    ("base64", "z85decode", 13),
    ("base64", "z85encode", 13),
    ("datetime", "date.strptime", 14),
    ("datetime", "time.strptime", 14),
    ("fractions", "Fraction.from_number", 14),
    ("heapq", "heapify_max", 14),
    ("heapq", "heappop_max", 14),
    ("heapq", "heappush_max", 14),
    ("heapq", "heappushpop_max", 14),
    ("heapq", "heapreplace_max", 14),
    ("itertools", "batched(strict)", 13),
    ("os.path", "isdevdrive", 13),
    ("pathlib", "Path.glob(recurse_symlinks)", 13),
    ("pathlib", "Path.is_dir(follow_symlinks)", 13),
    ("pathlib", "Path.is_file(follow_symlinks)", 13),
    ("pathlib", "Path.read_text(newline)", 13),
    ("pathlib", "Path.rglob(recurse_symlinks)", 13),
    ("pathlib", "PurePath.full_match", 13),
    ("pathlib", "UnsupportedOperation", 13),
    ("re", "PatternError", 13),
    ("statistics", "kde", 13),
    ("statistics", "kde_random", 13),
];

/// Returns the minor version of the Python 3 that adds `name`, written as `ADDED` writes it,
/// to the module `module`; `None` for a name every Python from 3.12 has.
#[must_use]
pub fn name_added_in(module: &str, name: &str) -> Option<u8> {
    ADDED
        .iter()
        .find(|(each_module, each_name, _)| *each_module == module && *each_name == name)
        .map(|(_, _, minor)| *minor)
}

/// Returns each addition, as `(module, name, minor version)`.
pub fn additions() -> impl Iterator<Item = (&'static str, &'static str, u8)> {
    ADDED.iter().copied()
}
