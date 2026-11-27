#!/usr/bin/env python3.15
"""Writes the names of CPython's standard library modules for the module loader (LIB-08).

The first table is the union of `sys.stdlib_module_names` of CPython 3.12, 3.13, 3.14 and
3.15, so a module any oracle version ships counts as standard library: the loader leaves an
import of one it cannot find to the checker, which says whether TyPy provides it.

The other two say where CPython reads a standard module a program's file has the name of
(MOD-18). A preloaded module is one every build has before it looks in the script's
directory: built in on every build, as `Modules/Setup.bootstrap.in` and the interpreter
itself build them, or imported at startup by every version, with the oracle's options and
without. A build-dependent module is any other one a version finds without reading the
script's directory first, or as an extension module or not at all, which other builds,
such as those for Windows, build in. With --check, it fails when the committed tables
differ from the ones it would write.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

OUTPUT = Path(__file__).resolve().parent.parent / "crates/typy-source/src/stdlib_names.rs"
ORACLES = ("3.12", "3.13", "3.14", "3.15")
NAMES = "import sys; print('\\n'.join(sorted(sys.stdlib_module_names)))"
# The modules `Modules/Setup.bootstrap.in` builds in on every build of CPython 3.12 to 3.15,
# which cannot be built as shared libraries, and those the interpreter itself defines.
ALWAYS_BUILT_IN = frozenset(
    """atexit faulthandler posix _signal _tracemalloc _codecs _collections errno _io itertools
    _sre _thread time _typing _weakref _abc _functools _locale _operator _stat _symtable
    builtins sys marshal _imp _warnings gc _ast _tokenize _string""".split()
)
# The options the conformance oracle runs CPython with, and none, as a program is run.
STARTS = (("-E", "-s", "-B", "-X", "utf8", "-W", "ignore::SyntaxWarning"), ())
# Prints each standard module with how the version finds it, as a script run first does.
CLASSIFY = """import sys
startup = set(sys.modules)
for name in sorted(sys.stdlib_module_names):
    if name in startup:
        print(name, "startup")
        continue
    for finder in sys.meta_path:
        spec = finder.find_spec(name, None)
        if spec is not None:
            kind = getattr(finder, "__name__", type(finder).__name__)
            if kind == "PathFinder":
                kind = "extension" if str(spec.origin).endswith((".so", ".pyd")) else "path"
            print(name, kind)
            break
    else:
        print(name, "none")
"""


def names() -> set[str]:
    """Returns the union of the standard library module names of the oracle versions."""
    found: set[str] = set()
    for version in ORACLES:
        output = subprocess.run(
            [f"python{version}", "-I", "-c", NAMES], check=True, capture_output=True, text=True
        ).stdout
        found.update(output.split())
    return found


def finding() -> dict[str, set[str]]:
    """Returns, for each standard module, how each version finds it from a script it runs."""
    kinds: dict[str, set[str]] = {}
    with tempfile.TemporaryDirectory() as directory:
        script = Path(directory) / "classify.py"
        script.write_text(CLASSIFY)
        for version in ORACLES:
            for options in STARTS:
                output = subprocess.run(
                    [f"python{version}", *options, str(script)],
                    check=True,
                    capture_output=True,
                    text=True,
                    cwd=directory,
                ).stdout
                for line in output.splitlines():
                    name, kind = line.split()
                    kinds.setdefault(name, set()).add(kind)
    return kinds


def constant(name: str, doc: str, values: list[str]) -> str:
    """Returns a sorted constant of names."""
    lines = "\n".join(f'    "{value}",' for value in values)
    return (
        f"/// {doc}\n#[rustfmt::skip]\n"
        f"pub(crate) const {name}: [&str; {len(values)}] = [\n{lines}\n];\n"
    )


def table() -> str:
    """Returns the source of the tables."""
    standard = names()
    kinds = finding()
    preloaded = sorted(
        name
        for name in standard
        if name in ALWAYS_BUILT_IN or kinds.get(name) == {"startup"}
    )
    build_dependent = sorted(
        name
        for name in standard
        if name not in preloaded and kinds.get(name, {"none"}) - {"path"}
    )
    return (
        "//! The names of CPython's standard library modules, the union of\n"
        "//! `sys.stdlib_module_names` of CPython 3.12 to 3.15, and where CPython reads\n"
        "//! one a program's file has the name of, written by\n"
        "//! `scripts/generate-stdlib-names.py` (LIB-08, MOD-18).\n\n"
        + constant("STDLIB_NAMES", "Every top-level standard library module name, sorted.", sorted(standard))
        + "\n"
        + constant(
            "PRELOADED_MODULES",
            "The standard modules every CPython build has before it reads the script's directory.",
            preloaded,
        )
        + "\n"
        + constant(
            "BUILD_DEPENDENT_MODULES",
            "The standard modules some CPython builds read from the script's directory first.",
            build_dependent,
        )
    )


def main() -> int:
    source = table()
    if "--check" in sys.argv[1:]:
        if OUTPUT.read_text() != source:
            print(f"{OUTPUT} differs from what CPython gives; run make stdlib-names")
            return 1
        return 0
    OUTPUT.write_text(source)
    return 0


if __name__ == "__main__":
    sys.exit(main())
