//! The standard library modules TyPy gives, each written in typed Python that CPython also
//! runs (ADR-0007, ADR-0119), embedded in the compiler. A program that imports one and has no
//! module of that name of its own gets the module's source, which the loader reads as one of
//! the program's modules (LIB-27).
#![forbid(unsafe_code)]

/// Each module TyPy gives, by its name, with its source.
const MODULES: [(&str, &str); 28] = [
    ("_frozendict", include_str!("../lib/_frozendict.py")),
    ("_fspath", include_str!("../lib/_fspath.py")),
    ("_glob", include_str!("../lib/_glob.py")),
    ("_re_casefix", include_str!("../lib/_re_casefix.py")),
    ("_re_compiler", include_str!("../lib/_re_compiler.py")),
    ("_re_constants", include_str!("../lib/_re_constants.py")),
    ("_re_engine", include_str!("../lib/_re_engine.py")),
    ("_re_parser", include_str!("../lib/_re_parser.py")),
    ("_strptime", include_str!("../lib/_strptime.py")),
    ("base64", include_str!("../lib/base64.py")),
    ("binascii", include_str!("../lib/binascii.py")),
    ("bisect", include_str!("../lib/bisect.py")),
    ("collections", include_str!("../lib/collections.py")),
    ("copy", include_str!("../lib/copy.py")),
    ("datetime", include_str!("../lib/datetime.py")),
    ("fractions", include_str!("../lib/fractions.py")),
    ("heapq", include_str!("../lib/heapq.py")),
    ("itertools", include_str!("../lib/itertools.py")),
    ("os", include_str!("../lib/os/__init__.py")),
    ("os.path", include_str!("../lib/os/path.py")),
    ("pathlib", include_str!("../lib/pathlib.py")),
    ("random", include_str!("../lib/random.py")),
    ("re", include_str!("../lib/re.py")),
    ("statistics", include_str!("../lib/statistics.py")),
    ("string", include_str!("../lib/string.py")),
    ("textwrap", include_str!("../lib/textwrap.py")),
    ("time", include_str!("../lib/time.py")),
    ("warnings", include_str!("../lib/warnings.py")),
];

/// Returns the source of the standard library module `name`, or `None` when TyPy gives no
/// module of that name in Python.
#[must_use]
pub fn source(name: &str) -> Option<&'static str> {
    MODULES
        .iter()
        .find(|(module, _)| *module == name)
        .map(|(_, source)| *source)
}

/// Returns true when the module `name` is a package: TyPy gives a module inside it, as
/// `os.path` is inside `os`.
#[must_use]
pub fn is_package(name: &str) -> bool {
    MODULES.iter().any(|(module, _)| {
        module
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// Returns the names of the modules TyPy gives in Python, in order.
pub fn names() -> impl Iterator<Item = &'static str> {
    MODULES.iter().map(|(module, _)| *module)
}

#[cfg(test)]
mod tests;
