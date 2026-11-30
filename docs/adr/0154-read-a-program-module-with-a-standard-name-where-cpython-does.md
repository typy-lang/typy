# ADR-0154: Read a program module with a standard name where CPython does

## Status

Accepted

## Date

2026-11-27

## Context

A program may hold a module whose name is that of a standard module, such
as `random.py` or `math.py` beside its main file. CPython finds a module
through `sys.meta_path`: its built-in modules first, then its frozen
modules, then the module path, whose first entry is the script's
directory. A module already imported at startup is never looked for
again. So where CPython reads such a module depends on the module:

- `sys`, `time`, `itertools`, `errno` and the other modules that
  `Modules/Setup.bootstrap.in` builds in on every build, and `os`, `abc`,
  `codecs`, `stat` and the other modules startup imports in every version,
  come from CPython itself. A program's file of the name is never read.
- A module CPython writes in Python, such as `random`, `re`, `copy` or
  `typing`, is read from the script's directory first. The program's file
  takes its place, also where a standard module imports it.
- `math`, `binascii`, `cmath`, `zlib` and the other modules written in C
  are built in on some builds, such as those for Windows and Debian, and
  are separate extension modules on others, such as those for Fedora and
  macOS, found after the script's directory. `nt` and `winreg` exist on
  Windows only, and `warnings` is imported at startup only when CPython
  runs with `-W`. Whether a program's file of such a name is read depends
  on the build or on how CPython is started.

TyPy's loader looked for every module in the program first, then among the
standard modules TyPy writes in Python, then among those it builds in. The
checker read `import math` as its built-in `math` all the same. With a
`math.py` beside the program, `from math import tau` read the program's
file and `math.pi` the built-in module.

## Options considered

1. Refuse every program module named like a standard module TyPy
   provides. Simple, but stricter than CPython for modules written in
   Python, whose meaning is defined.
2. Read each module where CPython reads it: never the program's file for a
   preloaded module, the program's file first for a module written in
   Python, and refuse a program module named like a build-dependent one.
3. Keep the loader's order and make the checker follow it. CPython never
   reads a program's `sys.py` or `os.py`, so programs would differ.

## Decision

TyPy uses option 2 (MOD-18). `scripts/generate-stdlib-names.py` writes two
tables beside the standard module names, from the oracle versions 3.12 to
3.15, each run with the oracle's options and without:

- `PRELOADED_MODULES`: the modules `Modules/Setup.bootstrap.in` and the
  interpreter build in on every build, and those every version imports at
  startup in both runs.
- `BUILD_DEPENDENT_MODULES`: every other standard module that some version
  imports at startup, finds as a built-in, frozen or extension module, or
  does not have.

The loader never looks in the program for a preloaded module or a module
inside one, such as `os.path`. A program module named like a build-dependent
one is E0202 at the import that reaches it. Any other standard module name
is looked for in the program first, so the program's file serves every
module that imports the name, TyPy's standard library included.

## Consequences

- `import os` and `import time` beside a program's `os.py` or `time.py`
  give the standard modules, as in CPython.
- A program's `random.py` replaces `random` for the whole program, as in
  CPython, and a standard module that needs a name it lacks is refused
  where it reads the name.
- A program's `math.py`, `warnings.py` or `binascii.py` is refused with a
  message that names the module; renaming it is the remedy.
- The tables follow the oracle's CPython builds, whose extra built-in
  modules count as build-dependent. A new CPython version may move a
  module, which `make check` reports through `--check`.

## Related requirements

MOD-01, MOD-18, LIB-08, STD-04
