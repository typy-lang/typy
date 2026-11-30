"""The names of `os` that path handling needs: `path`, `fspath`, `PathLike` and the
separators of POSIX systems. The rest of `os` is planned for TyPy 1.0 (LIB-07)."""

from _fspath import PathLike, fspath
from os import path

__all__ = [
    "PathLike",
    "altsep",
    "curdir",
    "defpath",
    "devnull",
    "extsep",
    "fspath",
    "linesep",
    "pardir",
    "path",
    "pathsep",
    "sep",
]

sep = "/"
altsep: str | None = None
extsep = "."
pathsep = ":"
curdir = "."
pardir = ".."
defpath = "/bin:/usr/bin"
devnull = "/dev/null"
linesep = "\n"
