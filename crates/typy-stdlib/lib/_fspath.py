"""`os.fspath` and `os.PathLike`, which `os` and `os.path` both give, in a module of their
own, as a module and the modules it imports may not import each other (MOD-05)."""

from typing import Protocol

__all__ = ["PathLike", "fspath"]


class PathLike[S](Protocol):
    """A class whose instances name a path in the file system through `__fspath__`."""

    def __fspath__(self) -> S: ...


def fspath[S: (str, bytes)](path: S | PathLike[S]) -> S:
    """Return the file system representation of the path.

    If str or bytes is passed in, it is returned unchanged. Otherwise the
    os.PathLike interface is used to get the path representation. If the
    path representation is not str or bytes, TypeError is raised. If the
    provided path is not str, bytes, or os.PathLike, TypeError is raised.
    """
    if isinstance(path, (str, bytes)):
        return path
    return path.__fspath__()
