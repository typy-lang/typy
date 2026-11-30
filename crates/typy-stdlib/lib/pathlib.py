"""Object-oriented filesystem paths.

This module provides classes to represent abstract paths and concrete
paths with operations that have semantics appropriate for different
operating systems.
"""

from collections.abc import Callable, Iterator

import _glob
import _typy
import os
from os import PathLike

__all__ = ["UnsupportedOperation", "PurePath", "PurePosixPath", "Path", "PosixPath"]

# The kinds of file of `st_mode`, as the `stat` module names them.
_S_IFMT = 0o170000
_S_IFDIR = 0o040000
_S_IFREG = 0o100000
_S_IFCHR = 0o020000
_S_IFBLK = 0o060000
_S_IFIFO = 0o010000
_S_IFSOCK = 0o140000

# The error number `Path.mkdir` and `Path.unlink` tell apart.
_ENOENT = 2

# The names of the codecs TyPy reads and writes text with, as CPython's codec registry
# spells them once normalised: lower case, with `-` and spaces as `_`.
_UTF_8 = ["utf_8", "u8", "utf", "utf8", "utf8_ucs2", "utf8_ucs4", "cp65001"]
_ASCII = [
    "ascii", "646", "ansi_x3.4_1968", "ansi_x3_4_1968", "ansi_x3.4_1986", "cp367",
    "csascii", "ibm367", "iso646_us", "iso_646.irv_1991", "iso_ir_6", "us", "us_ascii",
]
_LATIN_1 = [
    "latin_1", "8859", "cp819", "csisolatin1", "ibm819", "iso8859", "iso8859_1",
    "iso_8859_1", "iso_8859_1_1987", "iso_ir_100", "l1", "latin", "latin1",
]


def _decoded(data: bytes) -> str:
    """Returns a name the system gives as bytes as `os.fsdecode` gives it."""
    return data.decode("utf-8", "surrogateescape")


def _raise_errno(errno: int, path: str) -> None:
    """Raises the `OSError` subclass of `errno` about `path`, as `os` raises it."""
    raise OSError(errno, _typy.strerror(errno), path)


def _codec(encoding: str | None) -> int:
    """Returns which codec `encoding` names: 0 UTF-8, 1 ASCII, 2 Latin-1."""
    if encoding is None:
        return 0
    name = encoding.lower().replace("-", "_").replace(" ", "_")
    if name in _UTF_8:
        return 0
    if name in _ASCII:
        return 1
    if name in _LATIN_1:
        return 2
    raise LookupError(f"unknown encoding: {encoding}")


def _decode_utf_8(data: bytes, errors: str) -> str:
    if errors == "ignore":
        return data.decode("utf-8", "ignore")
    if errors == "replace":
        return data.decode("utf-8", "replace")
    if errors == "backslashreplace":
        return data.decode("utf-8", "backslashreplace")
    if errors == "surrogateescape":
        return data.decode("utf-8", "surrogateescape")
    return data.decode("utf-8", "strict")


def _decode_ascii(data: bytes, errors: str) -> str:
    if errors == "ignore":
        return data.decode("ascii", "ignore")
    if errors == "replace":
        return data.decode("ascii", "replace")
    if errors == "backslashreplace":
        return data.decode("ascii", "backslashreplace")
    if errors == "surrogateescape":
        return data.decode("ascii", "surrogateescape")
    return data.decode("ascii", "strict")


def _decoded_text(data: bytes, encoding: str | None, errors: str | None) -> str:
    """Returns `data` decoded as `open` in text mode decodes it, its newlines as they are."""
    codec = _codec(encoding)
    handler = "strict" if errors is None else errors
    try:
        if codec == 0:
            text = _decode_utf_8(data, handler)
        elif codec == 1:
            text = _decode_ascii(data, handler)
        else:
            text = data.decode("latin-1")
    except UnicodeDecodeError:
        # CPython looks a handler up only when the data needs one.
        if handler not in ("strict", "ignore", "replace", "backslashreplace", "surrogateescape"):
            raise LookupError(f"unknown error handler name {handler!r}")
        raise
    return text


def _encode_utf_8(text: str, errors: str) -> bytes:
    if errors == "ignore":
        return text.encode("utf-8", "ignore")
    if errors == "replace":
        return text.encode("utf-8", "replace")
    if errors == "backslashreplace":
        return text.encode("utf-8", "backslashreplace")
    if errors == "xmlcharrefreplace":
        return text.encode("utf-8", "xmlcharrefreplace")
    if errors == "surrogateescape":
        return text.encode("utf-8", "surrogateescape")
    return text.encode("utf-8", "strict")


def _encode_ascii(text: str, errors: str) -> bytes:
    if errors == "ignore":
        return text.encode("ascii", "ignore")
    if errors == "replace":
        return text.encode("ascii", "replace")
    if errors == "backslashreplace":
        return text.encode("ascii", "backslashreplace")
    if errors == "xmlcharrefreplace":
        return text.encode("ascii", "xmlcharrefreplace")
    if errors == "surrogateescape":
        return text.encode("ascii", "surrogateescape")
    return text.encode("ascii", "strict")


def _encode_latin_1(text: str, errors: str) -> bytes:
    if errors == "ignore":
        return text.encode("latin-1", "ignore")
    if errors == "replace":
        return text.encode("latin-1", "replace")
    if errors == "backslashreplace":
        return text.encode("latin-1", "backslashreplace")
    if errors == "xmlcharrefreplace":
        return text.encode("latin-1", "xmlcharrefreplace")
    if errors == "surrogateescape":
        return text.encode("latin-1", "surrogateescape")
    return text.encode("latin-1", "strict")


def _bytes_of(text: str, encoding: str | None, errors: str | None, newline: str | None) -> bytes:
    """Returns `text` encoded as `open` in text mode writes it."""
    if newline is not None and newline not in ("", "\n", "\r", "\r\n"):
        raise ValueError(f"illegal newline value: {newline}")
    codec = _codec(encoding)
    if newline == "\r" or newline == "\r\n":
        text = text.replace("\n", newline)
    handler = "strict" if errors is None else errors
    try:
        if codec == 0:
            return _encode_utf_8(text, handler)
        if codec == 1:
            return _encode_ascii(text, handler)
        return _encode_latin_1(text, handler)
    except UnicodeEncodeError:
        if handler not in (
            "strict", "ignore", "replace", "backslashreplace", "xmlcharrefreplace",
            "surrogateescape",
        ):
            raise LookupError(f"unknown error handler name {handler!r}")
        raise


def _format_parsed_parts(drv: str, root: str, tail: list[str]) -> str:
    if len(drv) > 0 or len(root) > 0:
        return drv + root + "/".join(tail)
    return "/".join(tail)


def _parse_pattern(pattern: str) -> list[str]:
    """Returns the parts of a relative pattern, with an empty last part when it ends in a
    slash; raises for an anchored or an empty one."""
    drv, root, rel = os.path.splitroot(pattern)
    if root or drv:
        raise NotImplementedError("Non-relative patterns are unsupported")
    parts = [x for x in rel.split("/") if len(x) > 0 and x != "."]
    if len(parts) == 0:
        raise ValueError(f"Unacceptable pattern: {pattern!r}")
    if rel.endswith("/"):
        parts.append("")
    return parts


def _parse_path(path: str) -> tuple[str, str, list[str]]:
    if len(path) == 0:
        return "", "", []
    drv, root, rel = os.path.splitroot(path)
    return drv, root, [x for x in rel.split("/") if len(x) > 0 and x != "."]


# The names, members and parameters Python 3.13 adds, `UnsupportedOperation`,
# `PurePath.full_match`, `follow_symlinks` of `is_dir` and `is_file`, `newline` of
# `read_text` and `recurse_symlinks` of `glob` and `rglob`, are read from that floor
# (LIB-32).
class UnsupportedOperation(NotImplementedError):
    """An exception that is raised when an unsupported operation is attempted."""


class PurePath:
    """Base class for manipulating paths without I/O.

    PurePath represents a filesystem path and offers operations which
    don't imply any actual filesystem I/O.  Depending on your system,
    instantiating a PurePath will return either a PurePosixPath or a
    PureWindowsPath object.  You can also instantiate either of these classes
    directly, regardless of your system.
    """

    _raw_paths: list[str]
    # The drive, the root and the parts after them, read from the paths once.
    _parsed: tuple[str, str, list[str]] | None

    def __init__(self, *args: str | PathLike[str]) -> None:
        self._raw_paths = [os.fspath(arg) for arg in args]
        self._parsed = None

    def _made(self, paths: list[str]) -> "PurePath":
        """Returns a new path of this path's class from `paths`."""
        made = PurePath()
        made._raw_paths = paths
        return made

    def with_segments(self, *pathsegments: str | PathLike[str]) -> "PurePath":
        """Construct a new path object from any number of path-like objects.
        Subclasses may override this method to customize how new path objects
        are created from methods like `iterdir()`.
        """
        return self._made([os.fspath(each) for each in pathsegments])

    def joinpath(self, *pathsegments: str | PathLike[str]) -> "PurePath":
        """Combine this path with one or several arguments, and return a
        new path representing either a subpath (if all arguments are relative
        paths) or a totally different path (if one of the arguments is
        anchored).
        """
        return self._made(self._joined([os.fspath(each) for each in pathsegments]))

    def _joined(self, paths: list[str]) -> list[str]:
        return [str(self)] + paths

    def __truediv__(self, key: str | PathLike[str]) -> "PurePath":
        return self._made([str(self), os.fspath(key)])

    def __rtruediv__(self, key: str | PathLike[str]) -> "PurePath":
        return self._made([os.fspath(key), str(self)])

    def __repr__(self) -> str:
        # On POSIX, CPython makes a PurePath a PurePosixPath and a Path a PosixPath.
        name = type(self).__name__
        if type(self) is PurePath:
            name = "PurePosixPath"
        elif type(self) is Path:
            name = "PosixPath"
        return f"{name}({self.as_posix()!r})"

    def __hash__(self) -> int:
        return hash(str(self))

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, PurePath):
            return NotImplemented
        return str(self) == str(other)

    def _ordered(self) -> list[str]:
        return str(self).split("/")

    def __lt__(self, other: "PurePath") -> bool:
        return self._ordered() < other._ordered()

    def __le__(self, other: "PurePath") -> bool:
        return self._ordered() <= other._ordered()

    def __gt__(self, other: "PurePath") -> bool:
        return self._ordered() > other._ordered()

    def __ge__(self, other: "PurePath") -> bool:
        return self._ordered() >= other._ordered()

    def __str__(self) -> str:
        """Return the string representation of the path, suitable for
        passing to system calls."""
        drv, root, tail = self._parts_of()
        return _format_parsed_parts(drv, root, tail) or "."

    def __fspath__(self) -> str:
        return str(self)

    def as_posix(self) -> str:
        """Return the string representation of the path with forward (/)
        slashes."""
        return str(self)

    def _parts_of(self) -> tuple[str, str, list[str]]:
        """Returns the drive, the root and the parts after them."""
        parsed = self._parsed
        if parsed is None:
            parsed = _parse_path(self._raw_path())
            self._parsed = parsed
        return parsed

    def _raw_path(self) -> str:
        paths = self._raw_paths
        if len(paths) == 1:
            return paths[0]
        if len(paths) > 0:
            return os.path.join(paths[0], *paths[1:])
        return ""

    def _from_parsed_parts(self, drv: str, root: str, tail: list[str]) -> "PurePath":
        path = self._made([_format_parsed_parts(drv, root, tail)])
        path._parsed = (drv, root, tail)
        return path

    @property
    def drive(self) -> str:
        """The drive prefix (letter or UNC path), if any."""
        return self._parts_of()[0]

    @property
    def root(self) -> str:
        """The root of the path, if any."""
        return self._parts_of()[1]

    @property
    def anchor(self) -> str:
        """The concatenation of the drive and root, or ''."""
        drv, root, _ = self._parts_of()
        return drv + root

    @property
    def parts(self) -> tuple[str, ...]:
        """An object providing sequence-like access to the
        components in the filesystem path."""
        drv, root, tail = self._parts_of()
        if len(drv) > 0 or len(root) > 0:
            return (drv + root,) + tuple(tail)
        return tuple(tail)

    @property
    def parent(self) -> "PurePath":
        """The logical parent of the path."""
        drv, root, tail = self._parts_of()
        if len(tail) == 0:
            return self
        return self._from_parsed_parts(drv, root, tail[:-1])

    @property
    def parents(self) -> "tuple[PurePath, ...]":
        """A sequence of this path's logical parents."""
        drv, root, tail = self._parts_of()
        return tuple(
            self._from_parsed_parts(drv, root, tail[:at]) for at in range(len(tail) - 1, -1, -1)
        )

    @property
    def name(self) -> str:
        """The final path component, if any."""
        tail = self._parts_of()[2]
        if len(tail) == 0:
            return ""
        return tail[-1]

    def _renamed(self, name: str) -> tuple[str, str, list[str]]:
        """Returns the parts of this path with its final component `name`."""
        if len(name) == 0 or "/" in name or name == ".":
            raise ValueError(f"Invalid name {name!r}")
        drv, root, tail = self._parts_of()
        if len(tail) == 0:
            raise ValueError(f"{self!r} has an empty name")
        renamed = tail.copy()
        renamed[-1] = name
        return drv, root, renamed

    def _stem_name(self, stem: str) -> str:
        """Returns the final component `with_stem(stem)` gives."""
        suffix = self.suffix
        if len(suffix) == 0:
            return stem
        if len(stem) == 0:
            raise ValueError(f"{self!r} has a non-empty suffix")
        return stem + suffix

    def _suffix_name(self, suffix: str) -> str:
        """Returns the final component `with_suffix(suffix)` gives."""
        stem = self.stem
        if len(stem) == 0:
            raise ValueError(f"{self!r} has an empty name")
        if len(suffix) > 0 and not suffix.startswith("."):
            raise ValueError(f"Invalid suffix {suffix!r}")
        return stem + suffix

    def with_name(self, name: str) -> "PurePath":
        """Return a new path with the file name changed."""
        drv, root, tail = self._renamed(name)
        return self._from_parsed_parts(drv, root, tail)

    def with_stem(self, stem: str) -> "PurePath":
        """Return a new path with the stem changed."""
        return self.with_name(self._stem_name(stem))

    def with_suffix(self, suffix: str) -> "PurePath":
        """Return a new path with the file suffix changed.  If the path
        has no suffix, add given suffix.  If the given suffix is an empty
        string, remove the suffix from the path.
        """
        return self.with_name(self._suffix_name(suffix))

    @property
    def stem(self) -> str:
        """The final path component, minus its last suffix."""
        name = self.name
        i = name.rfind(".")
        if i != -1:
            stem = name[:i]
            if len(stem.lstrip(".")) > 0:
                return stem
        return name

    @property
    def suffix(self) -> str:
        """The final component's last suffix, if any.

        This includes the leading period. For example: '.txt'
        """
        name = self.name.lstrip(".")
        i = name.rfind(".")
        if i != -1:
            return name[i:]
        return ""

    @property
    def suffixes(self) -> list[str]:
        """A list of the final component's suffixes, if any.

        These include the leading periods. For example: ['.tar', '.gz']
        """
        return ["." + ext for ext in self.name.lstrip(".").split(".")[1:]]

    def _relative_parts(self, other: str, walk_up: bool) -> list[str]:
        """Returns the parts of the path relative to `other`, as `relative_to` gives them."""
        base = PurePath(other)
        own_parents = PurePath(str(self)).parents
        own = PurePath(str(self))
        parts: list[str] = []
        found: PurePath | None = None
        for path in (base,) + base.parents:
            if path == own or path in own_parents:
                found = path
                break
            if not walk_up:
                raise ValueError(f"{str(self)!r} is not in the subpath of {str(base)!r}")
            if path.name == "..":
                raise ValueError(f"'..' segment in {str(base)!r} cannot be walked")
            parts.append("..")
        if found is None:
            raise ValueError(f"{str(self)!r} and {str(base)!r} have different anchors")
        parts.extend(self._parts_of()[2][len(found._parts_of()[2]) :])
        return parts

    def relative_to(self, other: str | PathLike[str], *, walk_up: bool = False) -> "PurePath":
        """Return the relative path to another path identified by the passed
        arguments.  If the operation is not possible (because this is not
        related to the other path), raise ValueError.

        The *walk_up* parameter controls whether `..` may be used to resolve
        the path.
        """
        return self._from_parsed_parts("", "", self._relative_parts(os.fspath(other), walk_up))

    def is_relative_to(self, other: str | PathLike[str]) -> bool:
        """Return True if the path is relative to another path or False."""
        base = PurePath(os.fspath(other))
        own = PurePath(str(self))
        return base == own or base in own.parents

    def is_absolute(self) -> bool:
        """True if the path is absolute (has both a root and, if applicable,
        a drive)."""
        for path in self._raw_paths:
            if path.startswith("/"):
                return True
        return False

    def full_match(
        self, pattern: str | PathLike[str], *, case_sensitive: bool | None = None
    ) -> bool:
        """
        Return True if this path matches the given glob-style pattern. The
        pattern is matched against the entire path.
        """
        written = PurePath(os.fspath(pattern))
        sensitive = True if case_sensitive is None else case_sensitive
        # An empty path is written `.`, which no wildcard matches, so it is read as "".
        path = str(self) if len(self.parts) > 0 else ""
        text = str(written) if len(written.parts) > 0 else ""
        return _glob.compile_pattern(text, sensitive, True).match(path) is not None

    def match(
        self, path_pattern: str | PathLike[str], *, case_sensitive: bool | None = None
    ) -> bool:
        """
        Return True if this path matches the given pattern. If the pattern is
        relative, matching is done from the right; otherwise, the entire path
        is matched. The recursive wildcard '**' is *not* supported by this
        method.
        """
        pattern = PurePath(os.fspath(path_pattern))
        sensitive = True if case_sensitive is None else case_sensitive
        path_parts = list(self.parts)
        path_parts.reverse()
        pattern_parts = list(pattern.parts)
        pattern_parts.reverse()
        if len(pattern_parts) == 0:
            raise ValueError("empty pattern")
        if len(path_parts) < len(pattern_parts):
            return False
        if len(path_parts) > len(pattern_parts) and pattern.anchor != "":
            return False
        for path_part, pattern_part in zip(path_parts, pattern_parts):
            if _glob.compile_pattern(pattern_part, sensitive, False).match(path_part) is None:
                return False
        return True


class PurePosixPath(PurePath):
    """PurePath subclass for non-Windows systems.

    On a POSIX system, instantiating a PurePath should return this object.
    However, you can also instantiate it directly on any system.
    """

    def _made(self, paths: list[str]) -> "PurePath":
        made = PurePosixPath()
        made._raw_paths = paths
        return made


class Path(PurePath):
    """PurePath subclass that can make system calls.

    Path represents a filesystem path but unlike PurePath, also offers
    methods to do system calls on path objects. Depending on your system,
    instantiating a Path will return either a PosixPath or a WindowsPath
    object. You can also instantiate a PosixPath or WindowsPath directly,
    but cannot instantiate a WindowsPath on a POSIX system or vice versa.
    """

    def _made(self, paths: list[str]) -> "Path":
        made = Path()
        made._raw_paths = paths
        return made

    def _from_parsed_parts(self, drv: str, root: str, tail: list[str]) -> "Path":
        path = self._made([_format_parsed_parts(drv, root, tail)])
        path._parsed = (drv, root, tail)
        return path

    def with_segments(self, *pathsegments: str | PathLike[str]) -> "Path":
        return self._made([os.fspath(each) for each in pathsegments])

    def joinpath(self, *pathsegments: str | PathLike[str]) -> "Path":
        return self._made(self._joined([os.fspath(each) for each in pathsegments]))

    def __truediv__(self, key: str | PathLike[str]) -> "Path":
        return self._made([str(self), os.fspath(key)])

    def __rtruediv__(self, key: str | PathLike[str]) -> "Path":
        return self._made([os.fspath(key), str(self)])

    @property
    def parent(self) -> "Path":
        drv, root, tail = self._parts_of()
        if len(tail) == 0:
            return self
        return self._from_parsed_parts(drv, root, tail[:-1])

    @property
    def parents(self) -> "tuple[Path, ...]":
        drv, root, tail = self._parts_of()
        return tuple(
            self._from_parsed_parts(drv, root, tail[:at]) for at in range(len(tail) - 1, -1, -1)
        )

    def with_name(self, name: str) -> "Path":
        drv, root, tail = self._renamed(name)
        return self._from_parsed_parts(drv, root, tail)

    def with_stem(self, stem: str) -> "Path":
        return self.with_name(self._stem_name(stem))

    def with_suffix(self, suffix: str) -> "Path":
        return self.with_name(self._suffix_name(suffix))

    def relative_to(self, other: str | PathLike[str], *, walk_up: bool = False) -> "Path":
        return self._from_parsed_parts("", "", self._relative_parts(os.fspath(other), walk_up))

    def _is_kind(self, kind: int, follow: bool) -> bool:
        fields = _typy.stat(str(self), follow)
        return len(fields) > 1 and fields[0] & _S_IFMT == kind

    def exists(self, *, follow_symlinks: bool = True) -> bool:
        """Whether this path exists.

        This method normally follows symlinks; to check whether a symlink exists,
        add the argument follow_symlinks=False.
        """
        if follow_symlinks:
            return os.path.exists(self)
        return os.path.lexists(self)

    def is_dir(self, *, follow_symlinks: bool = True) -> bool:
        """
        Whether this path is a directory.
        """
        if follow_symlinks:
            return os.path.isdir(self)
        return self._is_kind(_S_IFDIR, False)

    def is_file(self, *, follow_symlinks: bool = True) -> bool:
        """
        Whether this path is a regular file (also True for symlinks pointing
        to regular files).
        """
        if follow_symlinks:
            return os.path.isfile(self)
        return self._is_kind(_S_IFREG, False)

    def is_mount(self) -> bool:
        """Check if this path is a mount point"""
        return os.path.ismount(self)

    def is_symlink(self) -> bool:
        """Whether this path is a symbolic link."""
        return os.path.islink(self)

    def is_junction(self) -> bool:
        """Whether this path is a junction."""
        return os.path.isjunction(self)

    def is_block_device(self) -> bool:
        """Whether this path is a block device."""
        return self._is_kind(_S_IFBLK, True)

    def is_char_device(self) -> bool:
        """Whether this path is a character device."""
        return self._is_kind(_S_IFCHR, True)

    def is_fifo(self) -> bool:
        """Whether this path is a FIFO."""
        return self._is_kind(_S_IFIFO, True)

    def is_socket(self) -> bool:
        """Whether this path is a socket."""
        return self._is_kind(_S_IFSOCK, True)

    def samefile(self, other_path: str | PathLike[str]) -> bool:
        """Return whether other_path is the same or not as this file
        (as returned by os.path.samefile()).
        """
        return os.path.samefile(str(self), os.fspath(other_path))

    def read_bytes(self) -> bytes:
        """Open the file in bytes mode, read it, and close the file."""
        with open(str(self), "rb") as f:
            data = f.read()
        return data

    def read_text(
        self, encoding: str | None = None, errors: str | None = None, newline: str | None = None
    ) -> str:
        """
        Open the file in text mode, read it, and close the file.
        """
        if newline is not None and newline not in ("", "\n", "\r", "\r\n"):
            raise ValueError(f"illegal newline value: {newline}")
        text = _decoded_text(self.read_bytes(), encoding, errors)
        # Only universal newlines, `newline=None`, turn `\r\n` and `\r` into `\n`.
        if newline is None:
            return text.replace("\r\n", "\n").replace("\r", "\n")
        return text

    def write_bytes(self, data: bytes) -> int:
        """Open the file in bytes mode, write to it, and close the file."""
        with open(str(self), "wb") as f:
            written = f.write(data)
        return written

    def write_text(
        self,
        data: str,
        encoding: str | None = None,
        errors: str | None = None,
        newline: str | None = None,
    ) -> int:
        """Open the file in text mode, write to it, and close the file."""
        self.write_bytes(_bytes_of(data, encoding, errors, newline))
        return len(data)

    def glob(
        self,
        pattern: str | PathLike[str],
        *,
        case_sensitive: bool | None = None,
        recurse_symlinks: bool = False,
    ) -> "Iterator[Path]":
        """Iterate over this subtree and yield all existing files (of any
        kind, including directories) matching the given relative pattern.
        """
        # The pattern is read when glob is called, so a bad one raises there.
        parts = _parse_pattern(os.fspath(pattern))
        pedantic = case_sensitive is not None
        sensitive = True if case_sensitive is None else case_sensitive
        reversed_parts = list(parts)
        reversed_parts.reverse()
        select = _glob.selector(reversed_parts, sensitive, pedantic, True, recurse_symlinks)
        return self._globbed(select, parts[-1])

    def _globbed(self, select: _glob.Selector, last: str) -> "Iterator[Path]":
        """Yields the paths `select` finds, written as CPython's `glob` writes them."""
        root = str(self)
        anchor_length = len(self.anchor)
        for path in select.select(os.path.join(root, ""), False):
            if root == ".":
                path = path[2:]
            if last == "":
                path = path[:-1]
            elif last == "**" and len(path) > anchor_length and path[-1] == "/":
                path = path[:-1]
            yield self._made([path])

    def rglob(
        self,
        pattern: str | PathLike[str],
        *,
        case_sensitive: bool | None = None,
        recurse_symlinks: bool = False,
    ) -> "Iterator[Path]":
        """Recursively yield all existing files (of any kind, including
        directories) matching the given relative pattern, anywhere in
        this subtree.
        """
        return self.glob(
            os.path.join("**", os.fspath(pattern)),
            case_sensitive=case_sensitive,
            recurse_symlinks=recurse_symlinks,
        )

    def iterdir(self) -> "Iterator[Path]":
        """Yield path objects of the directory contents.

        The children are yielded in arbitrary order, and the
        special entries '.' and '..' are not included.
        """
        root_dir = str(self)
        names = [_decoded(each) for each in _typy.listdir(root_dir)]
        if root_dir == ".":
            return iter([self._made([name]) for name in names])
        return iter([self._made([root_dir, name]) for name in names])

    def walk(
        self,
        top_down: bool = True,
        on_error: Callable[[OSError], object] | None = None,
        follow_symlinks: bool = False,
    ) -> "Iterator[tuple[Path, list[str], list[str]]]":
        """Walk the directory tree from this directory, similar to os.walk()."""
        paths: list[Path] = [self]
        done: list[tuple[Path, list[str], list[str]]] = []
        while len(paths) > 0:
            top = paths.pop()
            try:
                names = [_decoded(each) for each in _typy.listdir(str(top))]
            except OSError as error:
                if on_error is not None:
                    on_error(error)
                continue
            dirnames: list[str] = []
            filenames: list[str] = []
            for name in names:
                if (top / name)._is_kind(_S_IFDIR, follow_symlinks):
                    dirnames.append(name)
                else:
                    filenames.append(name)
            if top_down:
                yield top, dirnames, filenames
            else:
                done.append((top, dirnames, filenames))
            for name in reversed(dirnames):
                paths.append(top / name)
        for entry in reversed(done):
            yield entry

    def absolute(self) -> "Path":
        """Return an absolute version of this path
        No normalization or symlink resolution is performed.

        Use resolve() to resolve symlinks and remove '..' segments.
        """
        if self.is_absolute():
            return self
        return self._made([_decoded(_typy.getcwd())] + self._raw_paths)

    @classmethod
    def cwd(cls) -> "Path":
        """Return a new path pointing to the current working directory."""
        return cls(_decoded(_typy.getcwd()))

    @classmethod
    def home(cls) -> "Path":
        """Return a new path pointing to expanduser('~')."""
        homedir = os.path.expanduser("~")
        if homedir == "~":
            raise RuntimeError("Could not determine home directory.")
        return cls(homedir)

    def resolve(self, strict: bool = False) -> "Path":
        """Make the path absolute, resolving all symlinks on the way and also
        normalizing it.
        """
        return self._made([os.path.realpath(str(self), strict=strict)])

    def expanduser(self) -> "Path":
        """Return a new path with expanded ~ and ~user constructs
        (as returned by os.path.expanduser)
        """
        drv, root, tail = self._parts_of()
        if len(drv) == 0 and len(root) == 0 and len(tail) > 0 and tail[0][:1] == "~":
            homedir = os.path.expanduser(tail[0])
            if homedir[:1] == "~":
                raise RuntimeError("Could not determine home directory.")
            home_drv, home_root, home_tail = _parse_path(homedir)
            return self._from_parsed_parts(home_drv, home_root, home_tail + tail[1:])
        return self

    def readlink(self) -> "Path":
        """Return the path to which the symbolic link points."""
        return self._made([_decoded(_typy.readlink(str(self)))])

    def touch(self, mode: int = 0o666, exist_ok: bool = True) -> None:
        """Create this file with the given access mode, if it doesn't exist."""
        errno = _typy.touch(str(self), mode, exist_ok)
        if errno != 0:
            _raise_errno(errno, str(self))

    def mkdir(self, mode: int = 0o777, parents: bool = False, exist_ok: bool = False) -> None:
        """Create a new directory at this given path."""
        errno = _typy.mkdir(str(self), mode)
        if errno == 0:
            return
        if errno == _ENOENT and parents and self.parent != self:
            self.parent.mkdir(parents=True, exist_ok=True)
            self.mkdir(mode, parents=False, exist_ok=exist_ok)
            return
        # Cannot rely on checking for EEXIST, since the operating system
        # could give priority to other errors like EACCES or EROFS
        if errno == _ENOENT or not exist_ok or not self.is_dir():
            _raise_errno(errno, str(self))

    def unlink(self, missing_ok: bool = False) -> None:
        """Remove this file or link.
        If the path is a directory, use rmdir() instead.
        """
        errno = _typy.unlink(str(self))
        if errno != 0 and not (missing_ok and errno == _ENOENT):
            _raise_errno(errno, str(self))

    def rmdir(self) -> None:
        """Remove this directory.  The directory must be empty."""
        errno = _typy.rmdir(str(self))
        if errno != 0:
            _raise_errno(errno, str(self))

    def rename(self, target: str | PathLike[str]) -> "Path":
        """Rename this path to the target path.

        The target path may be absolute or relative. Relative paths are
        interpreted relative to the current working directory, *not* the
        directory of the Path object.

        Returns the new Path instance pointing to the target path.
        """
        name = os.fspath(target)
        errno = _typy.rename(str(self), name)
        if errno != 0:
            raise OSError(errno, _typy.strerror(errno), str(self), None, name)
        return self._made([name])

    def replace(self, target: str | PathLike[str]) -> "Path":
        """Rename this path to the target path, overwriting if that path exists.

        The target path may be absolute or relative. Relative paths are
        interpreted relative to the current working directory, *not* the
        directory of the Path object.

        Returns the new Path instance pointing to the target path.
        """
        return self.rename(os.fspath(target))


class PosixPath(Path):
    """Path subclass for non-Windows systems.

    On a POSIX system, instantiating a Path should return this object.
    """

    def _made(self, paths: list[str]) -> "Path":
        made = PosixPath()
        made._raw_paths = paths
        return made
