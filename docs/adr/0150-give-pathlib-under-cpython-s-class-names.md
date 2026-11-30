# ADR-0150: Give pathlib under CPython's class names

## Status

Accepted

## Date

2026-11-27

## Context

CPython's `pathlib` has `PurePath` and `Path`, whose `__new__` makes a
`PurePosixPath` or a `PosixPath` on POSIX, and `PosixPath` derives from
both `Path` and `PurePosixPath`. Each method that makes a path calls
`with_segments`, which builds `type(self)(...)`, so a class derived from
`Path` gets paths of its own class. TyPy has no `__new__`, no multiple
inheritance before 1.0, no call of `type(self)` (FUN-16, 0.14), and no
class alias that is also a type: `Path = PosixPath` names a value only.
`Path.parents` holds paths of the class, which a program reads as
`Path` (`for parent in path.parents: (parent / ".git").exists()`).

## Options considered

1. **Classes under their own names, written as CPython's objects.**
   `PurePath`, `PurePosixPath(PurePath)`, `Path(PurePath)` and
   `PosixPath(Path)`; `PurePath(...)` and `Path(...)` write their `repr`
   as `PurePosixPath(...)` and `PosixPath(...)`.
2. **A class alias.** `PurePath` and `Path` name `PurePosixPath` and
   `PosixPath`, which needs aliases of classes in the checker, and makes
   `Path is PosixPath`, which CPython says is false.
3. **Wait for `type(self)(...)` and multiple inheritance.** `pathlib`
   waits for releases after 0.13.

## Decision

Option 1. Each class makes the paths of its methods through `_made`,
which it defines again, and `Path` defines again each method of
`PurePath` that makes a path, with `Path` as its result, as `datetime`
does for its class methods. A `tuple[Path, ...]` is held where a
`tuple[PurePath, ...]` is (CLS-04), so `Path.parents` gives `Path`
objects. The members `pathlib` gives in 0.13 are those of Python 3.12
with CPython 3.15's results; `glob`, `rglob`, `match` and `full_match`
come with `re`, and the rest is planned for 0.14 (LIB-43).

## Consequences

- `print(Path("/tmp"))`, `repr` and `isinstance(p, Path)` are CPython's.
- `type(Path("x")).__name__` is `Path` where CPython gives `PosixPath`,
  and `isinstance(Path("x"), PurePosixPath)` is false where CPython says
  true.
- A path made from a path of a class derived from `Path` is a `Path`
  unless the class defines `_made` again.
- `parents` is a `tuple`, where CPython gives a sequence of its own.

## Related requirements

LIB-35, LIB-43, CLS-04, CLS-53, ADR-0149.
