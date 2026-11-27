# ADR-0149: Give os as a package of path names, and call `__fspath__`

## Status

Accepted

## Date

2026-11-27

## Context

`os.path` comes in 0.13 (LIB-35), but most programs write `import os`
and then `os.path.join(...)`, and the rest of `os` is planned for 1.0
(LIB-07). CPython's `os.path` functions and `open` take a `str`, a
`bytes`, or an object whose class defines `__fspath__`, which
`pathlib.Path` is; typeshed types them with `os.PathLike[AnyStr]`. TyPy
refused `__fspath__` as a special method planned after 1.0 (CLS-07),
and `open` took a `str` or a descriptor only. CPython's `posixpath`
imports `os`, and `os` imports `posixpath`, which a TyPy program may not
do (MOD-05).

## Options considered

1. **Only `import os.path`, and `str` paths.** `import os` stays
   refused, and `pathlib.Path` cannot reach `open` or `os.path` as in
   CPython.
2. **`os` as a package of its path names, with path objects.** `import
   os` gives `os.path` and the names it needs, the rest of `os` is
   refused by name, and `__fspath__` is a special method that `os.fspath`,
   `os.path` and `open` call.

## Decision

Option 2.

- **A package in the standard library.** `typy-stdlib` gives `os`
  (`lib/os/__init__.py`) and `os.path` (`lib/os/path.py`); a module is a
  package when the library holds a module inside it, and the loader
  reads it as a package of the program is read. `os.fspath` and
  `os.PathLike` live in the private `_fspath`, which both import, so
  neither imports the other.
- **Path objects.** `__fspath__` takes only `self` and returns a `str`,
  a `bytes` or a type parameter. `os.PathLike[S]` is a protocol, so a
  class with `__fspath__` is held where it is declared, and `isinstance`
  with it is refused as with any protocol (GEN-05).
- **Typed once for `str` and `bytes`.** Each function of `os.path` is
  generic over `[S: (str, bytes)]` and takes `S | PathLike[S]`, so a
  copy calls `__fspath__` of the class it is given directly, and no
  value is held as `Any`. The checker solves such a union member by
  member, gives a protocol parameter no argument solves the protocol
  itself, and gives a constrained parameter its first constraint when
  only another member of a union took the argument and the result does
  not name it, as `S` of `int | S | PathLike[S]` for a descriptor.
- **The rest of `os`.** Each name of `os.__all__` of CPython 3.12 to
  3.15 that `os` does not give is E0201, planned for 1.0 (LIB-07).
- **The operating system.** `_typy` gives `stat`, `fstat`, `getcwd`,
  `readlink`, `strerror`, `getenv` and `home`, over `stat`, `lstat`,
  `fstat`, `getcwd`, `readlink`, `getenv`, `getpwnam_r` and
  `getpwuid_r` of the C library, reading `struct stat` and `struct
  passwd` as each target lays them out. A failed `stat` gives its error
  number, and `os.path` raises CPython's `OSError` subclass naming the
  path as it was given, a `str` or a `bytes`.
- **`open`.** `open` calls `__fspath__` of a path object, and reads a
  `bytes` path as `os.fsdecode` does, since a file's `name` is a `str`.

## Consequences

- `import os` and `os.path.join(...)` work, and `os.listdir` names the
  release that gives it.
- `pathlib.Path` reaches `open` and `os.path` as in CPython once it
  defines `__fspath__` (LIB-35).
- A file opened by a `bytes` path has the decoded path as its `name`
  and in its errors, where CPython keeps the bytes.
- `commonpath` and `commonprefix` take a sequence of `str` or of `bytes`
  only, since a `list[str]` is not held where a sequence of `str` or
  path objects is declared.
- A library export may no longer be named `stat`, `lstat`, `getcwd`,
  `readlink`, `getenv`, `getuid`, `getpwnam_r` or `getpwuid_r`, which
  the runtime calls (FFI-05).

## Related requirements

CLS-53, LIB-42, LIB-35, LIB-07, GEN-17, ADR-0119, ADR-0130.
