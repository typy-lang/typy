"""Common operations on POSIX pathnames.

Instead of importing this module directly, import os and refer to
this module as os.path.  The "os.path" name is an alias for this
module on POSIX systems.

Some of this can actually be useful on non-POSIX systems too, e.g.
for manipulation of the pathname component of URLs.
"""

import sys
from collections.abc import Iterable, Sequence

import _typy
from _fspath import PathLike, fspath

__all__ = [
    "normcase",
    "isabs",
    "join",
    "splitdrive",
    "splitroot",
    "split",
    "splitext",
    "basename",
    "dirname",
    "commonprefix",
    "getsize",
    "getmtime",
    "getatime",
    "getctime",
    "islink",
    "exists",
    "lexists",
    "isdir",
    "isfile",
    "ismount",
    "expanduser",
    "expandvars",
    "normpath",
    "abspath",
    "samefile",
    "sameopenfile",
    "curdir",
    "pardir",
    "sep",
    "pathsep",
    "defpath",
    "altsep",
    "extsep",
    "devnull",
    "realpath",
    "supports_unicode_filenames",
    "relpath",
    "commonpath",
    "isjunction",
    "isdevdrive",
    "ALLOW_MISSING",
]

curdir = "."
pardir = ".."
extsep = "."
sep = "/"
pathsep = ":"
defpath = "/bin:/usr/bin"
altsep: str | None = None
devnull = "/dev/null"
supports_unicode_filenames = sys.platform == "darwin"

# The kinds of file of `st_mode`, as the `stat` module names them.
_S_IFMT = 0o170000
_S_IFDIR = 0o040000
_S_IFREG = 0o100000
_S_IFLNK = 0o120000

class _AllowMissing:
    """Special value for use in realpath()."""

    def __repr__(self) -> str:
        return "os.path.ALLOW_MISSING"


ALLOW_MISSING = _AllowMissing()

# The error numbers `realpath` raises itself, which macOS numbers otherwise for a loop.
_ENOENT = 2
_ENOTDIR = 20
_ELOOP = 62 if sys.platform == "darwin" else 40


def _decoded(data: bytes) -> str:
    """Returns a path the system gives as bytes as `os.fsdecode` gives it."""
    return data.decode("utf-8", "surrogateescape")


def _text[S: (str, bytes)](path: S) -> str:
    """Returns a path as the `str` `_typy` takes, as `os.fsdecode` gives it."""
    if isinstance(path, bytes):
        return _decoded(path)
    return path


def _get_sep[S: (str, bytes)](path: S) -> S:
    if isinstance(path, bytes):
        return b"/"
    return "/"


def _raise_errno[S: (str, bytes)](errno: int, path: S) -> None:
    """Raises the `OSError` subclass of `errno` about `path`, as `os.stat` raises it."""
    raise OSError(errno, _typy.strerror(errno), path)


def _status[S: (str, bytes)](path: int | S | PathLike[S], follow: bool) -> list[int]:
    """Returns the fields `os.stat(path)` gives, or `os.lstat` when `follow` is false: the
    mode, inode, device, links, owner, group, size, and the seconds and nanoseconds of the
    access, modification and change times; an `int` is an open descriptor."""
    if isinstance(path, int):
        return _typy.fstat(int(path), True)
    name = fspath(path)
    fields = _typy.stat(_text(name), follow)
    if len(fields) == 1:
        _raise_errno(fields[0], name)
    return fields


def _is_kind(mode: int, kind: int) -> bool:
    return mode & _S_IFMT == kind


def _seconds(fields: list[int], at: int) -> float:
    """Returns a time of a status as `os.stat` gives `st_mtime`: seconds plus nanoseconds."""
    return float(fields[at]) + float(fields[at + 1]) * 1e-9


# Normalize the case of a pathname.  Trivial in Posix, string.lower on Mac.
# On MS-DOS this may also turn slashes into backslashes; however, other
# normalizations (such as optimizing '../' away) are not allowed
# (another function should be defined to do that).


def normcase[S: (str, bytes)](s: S | PathLike[S]) -> S:
    """Normalize case of pathname.  Has no effect under Posix"""
    return fspath(s)


# Return whether a path is absolute.
# Trivial in Posix, harder on the Mac or MS-DOS.


def isabs[S: (str, bytes)](s: S | PathLike[S]) -> bool:
    """Test whether a path is absolute"""
    path = fspath(s)
    return path.startswith(_get_sep(path))


# Join pathnames.
# Ignore the previous parts if a part is absolute.
# Insert a '/' unless the first part is empty or already ends in '/'.


def join[S: (str, bytes)](a: S | PathLike[S], /, *paths: S | PathLike[S]) -> S:
    """Join two or more pathname components, inserting '/' as needed.
    If any component is an absolute path, all previous path components
    will be discarded.  An empty last part will result in a path that
    ends with a separator."""
    path = fspath(a)
    sep = _get_sep(path)
    for each in paths:
        b = fspath(each)
        if b.startswith(sep) or len(path) == 0:
            path = b
        elif path.endswith(sep):
            path += b
        else:
            path += sep + b
    return path


# Split a path in head (everything up to the last '/') and tail (the
# rest).  If the path ends in '/', tail will be empty.  If there is no
# '/' in the path, head  will be empty.
# Trailing '/'es are stripped from head unless it is the root.


def split[S: (str, bytes)](p: S | PathLike[S]) -> tuple[S, S]:
    """Split a pathname.  Returns tuple "(head, tail)" where "tail" is
    everything after the final slash.  Either part may be empty."""
    path = fspath(p)
    sep = _get_sep(path)
    i = path.rfind(sep) + 1
    head, tail = path[:i], path[i:]
    if len(head) > 0 and head != sep * len(head):
        head = head.rstrip(sep)
    return head, tail


# Split a path in root and extension.
# The extension is everything starting at the last dot in the last
# pathname component; the root is everything before that.
# It is always true that root + ext == p.


def splitext[S: (str, bytes)](p: S | PathLike[S]) -> tuple[S, S]:
    """Split the extension from a pathname.

    Extension is everything from the last dot to the end, ignoring
    leading dots.  Returns "(root, ext)"; ext may be empty."""
    path = fspath(p)
    if isinstance(path, bytes):
        sep = b"/"
        extsep = b"."
    else:
        sep = "/"
        extsep = "."
    sep_index = path.rfind(sep)
    dot_index = path.rfind(extsep)
    if dot_index > sep_index:
        # skip all leading dots
        filename_index = sep_index + 1
        while filename_index < dot_index:
            if path[filename_index : filename_index + 1] != extsep:
                return path[:dot_index], path[dot_index:]
            filename_index += 1
    return path, path[:0]


# Split a pathname into a drive specification and the rest of the
# path.  Useful on DOS/Windows/NT; on Unix, the drive is always empty.


def splitdrive[S: (str, bytes)](p: S | PathLike[S]) -> tuple[S, S]:
    """Split a pathname into drive and path. On Posix, drive is always
    empty."""
    path = fspath(p)
    return path[:0], path


def splitroot[S: (str, bytes)](p: S | PathLike[S]) -> tuple[S, S, S]:
    """Split a pathname into drive, root and tail.

    The tail contains anything after the root."""
    path = fspath(p)
    if isinstance(path, bytes):
        sep = b"/"
        empty = b""
    else:
        sep = "/"
        empty = ""
    if path[:1] != sep:
        # Relative path, e.g.: 'foo'
        return empty, empty, path
    if path[1:2] != sep or path[2:3] == sep:
        # Absolute path, e.g.: '/foo', '///foo', '////foo', etc.
        return empty, sep, path[1:]
    # Precisely two leading slashes, e.g.: '//foo'. Implementation defined per POSIX, see
    # https://pubs.opengroup.org/onlinepubs/9699919799/basedefs/V1_chap04.html#tag_04_13
    return empty, path[:2], path[2:]


# Return the tail (basename) part of a path, same as split(path)[1].


def basename[S: (str, bytes)](p: S | PathLike[S]) -> S:
    """Returns the final component of a pathname"""
    path = fspath(p)
    i = path.rfind(_get_sep(path)) + 1
    return path[i:]


# Return the head (dirname) part of a path, same as split(path)[0].


def dirname[S: (str, bytes)](p: S | PathLike[S]) -> S:
    """Returns the directory component of a pathname"""
    return split(fspath(p))[0]


# Does a path exist?
# This is false for dangling symbolic links on systems that support them.


def exists[S: (str, bytes)](path: int | S | PathLike[S]) -> bool:
    """Test whether a path exists.  Returns False for broken symbolic links"""
    try:
        _status(path, True)
    except (OSError, ValueError):
        return False
    return True


# Being true for dangling symbolic links is also useful.


def lexists[S: (str, bytes)](path: S | PathLike[S]) -> bool:
    """Test whether a path exists.  Returns True for broken symbolic links"""
    try:
        _status(path, False)
    except (OSError, ValueError):
        return False
    return True


# This follows symbolic links, so both islink() and isdir() can be true
# for the same path on systems that support symlinks


def isfile[S: (str, bytes)](path: int | S | PathLike[S]) -> bool:
    """Test whether a path is a regular file"""
    try:
        fields = _status(path, True)
    except (OSError, ValueError):
        return False
    return _is_kind(fields[0], _S_IFREG)


# Is a path a directory?
# This follows symbolic links, so both islink() and isdir()
# can be true for the same path on systems that support symlinks


def isdir[S: (str, bytes)](s: int | S | PathLike[S]) -> bool:
    """Return true if the pathname refers to an existing directory."""
    try:
        fields = _status(s, True)
    except (OSError, ValueError):
        return False
    return _is_kind(fields[0], _S_IFDIR)


# Is a path a symbolic link?
# This will always return false on systems where os.lstat doesn't exist.


def islink[S: (str, bytes)](path: S | PathLike[S]) -> bool:
    """Test whether a path is a symbolic link"""
    try:
        fields = _status(path, False)
    except (OSError, ValueError):
        return False
    return _is_kind(fields[0], _S_IFLNK)


# Is a path a junction?


def isjunction[S: (str, bytes)](path: S | PathLike[S]) -> bool:
    """Test whether a path is a junction
    Junctions are not supported on the current platform"""
    fspath(path)
    return False


def isdevdrive[S: (str, bytes)](path: S | PathLike[S]) -> bool:
    """Determines whether the specified path is on a Windows Dev Drive.
    Dev Drives are not supported on the current platform"""
    # Python 3.13's, which a program reads from that floor (LIB-32).
    fspath(path)
    return False


def getsize[S: (str, bytes)](filename: int | S | PathLike[S]) -> int:
    """Return the size of a file, reported by os.stat()."""
    return _status(filename, True)[6]


def getmtime[S: (str, bytes)](filename: int | S | PathLike[S]) -> float:
    """Return the last modification time of a file, reported by os.stat()."""
    return _seconds(_status(filename, True), 9)


def getatime[S: (str, bytes)](filename: int | S | PathLike[S]) -> float:
    """Return the last access time of a file, reported by os.stat()."""
    return _seconds(_status(filename, True), 7)


def getctime[S: (str, bytes)](filename: int | S | PathLike[S]) -> float:
    """Return the metadata change time of a file, reported by os.stat()."""
    return _seconds(_status(filename, True), 11)


# Return the longest prefix of all list elements.


def commonprefix[S: (str, bytes)](m: Sequence[S]) -> S | str:
    "Given a list of pathnames, returns the longest common leading component"
    import warnings

    warnings.warn(
        "os.path.commonprefix() is deprecated. Use os.path.commonpath() for longest path "
        "prefix.",
        category=DeprecationWarning,
        stacklevel=2,
    )
    if len(m) == 0:
        return ""
    s1 = min(m)
    s2 = max(m)
    for i in range(len(s1)):
        if s1[i : i + 1] != s2[i : i + 1]:
            return s1[:i]
    return s1


# Are two filenames really pointing to the same file?


def samefile[S: (str, bytes), T: (str, bytes)](
    f1: int | S | PathLike[S], f2: int | T | PathLike[T]
) -> bool:
    """Test whether two pathnames reference the same actual file or directory

    This is determined by the device number and i-node number and
    raises an exception if an os.stat() call on either pathname fails.
    """
    s1 = _status(f1, True)
    s2 = _status(f2, True)
    return s1[1] == s2[1] and s1[2] == s2[2]


def _open_status(descriptor: int) -> list[int]:
    """Returns the fields `os.fstat` gives, whose error names no file."""
    fields = _typy.fstat(descriptor, False)
    if len(fields) == 1:
        raise OSError(fields[0], _typy.strerror(fields[0]))
    return fields


# Are two open files really referencing the same file?
# (Not necessarily the same file descriptor!)


def sameopenfile(fp1: int, fp2: int) -> bool:
    """Test whether two open file objects reference the same file"""
    s1 = _open_status(fp1)
    s2 = _open_status(fp2)
    return s1[1] == s2[1] and s1[2] == s2[2]


# Is a path a mount point?
# (Does this work for all UNIXes?  Is it even guaranteed to work by Posix?)


def ismount[S: (str, bytes)](path: S | PathLike[S]) -> bool:
    """Test whether a path is a mount point"""
    try:
        s1 = _status(path, False)
    except (OSError, ValueError):
        # It doesn't exist -- so not a mount point. :-)
        return False
    # A symlink can never be a mount point
    if _is_kind(s1[0], _S_IFLNK):
        return False
    name = fspath(path)
    parent = join(name, _dots(name))
    try:
        s2 = _status(parent, False)
    except OSError:
        try:
            s2 = _status(realpath(parent), False)
        except OSError:
            return False
    # path/.. on a different device as path or the same i-node as path
    return s1[2] != s2[2] or s1[1] == s2[1]


def _dots[S: (str, bytes)](path: S) -> S:
    """Returns `..` of the type of `path`."""
    if isinstance(path, bytes):
        return b".."
    return ".."


def _home(name: str) -> list[bytes]:
    """Returns the home directory of the named user, or of the process's own for an empty
    name, as `pwd` gives it, or nothing."""
    if "\x00" in name:
        raise ValueError("embedded null character")
    return _typy.home(name)


def _variable(name: str) -> list[bytes]:
    """Returns the value of an environment variable as `os.environ` holds it, or nothing."""
    if "\x00" in name:
        return []
    return _typy.getenv(name)


# Expand paths beginning with '~' or '~user'.
# '~' means $HOME; '~user' means that user's home directory.
# If the path doesn't begin with '~', or if the user or $HOME is unknown,
# the path is returned unchanged (leaving error reporting to whatever
# function is called with the expanded path as argument).


def expanduser[S: (str, bytes)](path: S | PathLike[S]) -> S:
    """Expand ~ and ~user constructions.  If user or $HOME is unknown,
    do nothing."""
    name = fspath(path)
    if isinstance(name, bytes):
        tilde = b"~"
    else:
        tilde = "~"
    if not name.startswith(tilde):
        return name
    sep = _get_sep(name)
    i = name.find(sep, 1)
    if i < 0:
        i = len(name)
    if i == 1:
        homes = _variable("HOME")
        if len(homes) == 0:
            homes = _home("")
    else:
        homes = _home(_text(name[1:i]))
    # A user or a home the system does not know leaves the path unchanged.
    if len(homes) == 0:
        return name
    if isinstance(name, bytes):
        userhome = homes[0]
    else:
        userhome = _decoded(homes[0])
    userhome = userhome.rstrip(sep)
    return (userhome + name[i:]) or sep


def _is_word[S: (str, bytes)](character: S) -> bool:
    """Returns true for a character `\\w` takes under `re.ASCII`."""
    if isinstance(character, bytes):
        return character.isalnum() or character == b"_"
    return character.isascii() and (character.isalnum() or character == "_")


# Expand paths containing shell variable substitutions.
# This expands the forms $variable and ${variable} only.
# Non-existent variables are left unchanged.


def expandvars[S: (str, bytes)](path: S | PathLike[S]) -> S:
    """Expand shell variables of form $var and ${var}.  Unknown variables
    are left unchanged."""
    text = fspath(path)
    if isinstance(text, bytes):
        dollar = b"$"
        start = b"{"
        end = b"}"
        empty = b""
    else:
        dollar = "$"
        start = "{"
        end = "}"
        empty = ""
    if dollar not in text:
        return text
    # Each match of `\$(\w+|\{[^}]*\}?)`, as `re.sub` finds them from the left.
    pieces: list[S] = []
    done = 0
    at = text.find(dollar)
    while at >= 0:
        after = at + 1
        if text[after : after + 1] == start:
            close = text.find(end, after + 1)
            stop = len(text) if close < 0 else close + 1
        else:
            stop = after
            while stop < len(text) and _is_word(text[stop : stop + 1]):
                stop += 1
            if stop == after:
                at = text.find(dollar, after)
                continue
        name = text[after:stop]
        value = text[at:stop]
        if name.startswith(start):
            name = name[1:-1] if name.endswith(end) else empty
        if len(name) > 0:
            found = _variable(_text(name))
            if len(found) > 0:
                if isinstance(text, bytes):
                    value = found[0]
                else:
                    value = _decoded(found[0])
        pieces.append(text[done:at])
        pieces.append(value)
        done = stop
        at = text.find(dollar, stop)
    pieces.append(text[done:])
    return empty.join(pieces)


# Normalize a path, e.g. A//B, A/./B and A/foo/../B all become A/B.
# It should be understood that this may change the meaning of the path
# if it contains symbolic links!


def normpath[S: (str, bytes)](path: S | PathLike[S]) -> S:
    """Normalize path, eliminating double slashes, etc."""
    text = fspath(path)
    if isinstance(text, bytes):
        sep = b"/"
        dot = b"."
        dotdot = b".."
    else:
        sep = "/"
        dot = "."
        dotdot = ".."
    if len(text) == 0:
        return dot
    _, initial_slashes, rest = splitroot(text)
    new_comps: list[S] = []
    for comp in rest.split(sep):
        if len(comp) == 0 or comp == dot:
            continue
        if (
            comp != dotdot
            or (len(initial_slashes) == 0 and len(new_comps) == 0)
            or (len(new_comps) > 0 and new_comps[-1] == dotdot)
        ):
            new_comps.append(comp)
        elif len(new_comps) > 0:
            new_comps.pop()
    return (initial_slashes + sep.join(new_comps)) or dot


def abspath[S: (str, bytes)](path: S | PathLike[S]) -> S:
    """Return an absolute path."""
    text = fspath(path)
    if isinstance(text, bytes):
        if not text.startswith(b"/"):
            text = join(_typy.getcwd(), text)
    elif not text.startswith("/"):
        text = join(_decoded(_typy.getcwd()), text)
    return normpath(text)


def _link[S: (str, bytes)](path: S) -> S:
    """Returns the target of the symbolic link at `path`, as `os.readlink` does."""
    target = _typy.readlink(_text(path))
    if isinstance(path, bytes):
        return target
    return _decoded(target)


# Return a canonical path (i.e. the absolute location of a file on the
# filesystem).


def realpath[S: (str, bytes)](
    filename: S | PathLike[S], *, strict: bool | _AllowMissing = False
) -> S:
    """Return the canonical path of the specified filename, eliminating any
    symbolic links encountered in the path."""
    name = fspath(filename)
    if isinstance(name, bytes):
        sep = b"/"
        curdir = b"."
        pardir = b".."
    else:
        sep = "/"
        curdir = "."
        pardir = ".."
    # The stack of unresolved path parts. When popped, a special value of None
    # indicates that a symlink target has been resolved, and that the original
    # symlink path can be retrieved by popping again.
    rest: list[S | None] = []
    for part in reversed(name.rstrip(sep).split(sep)):
        rest.append(part)
    # Number of unprocessed parts in 'rest'. This can differ from len(rest)
    # later, because 'rest' might contain markers for unresolved symlinks.
    part_count = len(rest)
    # The resolved path, which is absolute throughout this function.
    # Note: getcwd() returns a normalized and symlink-free path.
    if name.startswith(sep):
        path = sep
    else:
        path = abspath(curdir)
    trailing_sep = name.endswith(sep)
    # Mapping from symlink paths to *fully resolved* symlink targets. If a
    # symlink is encountered but not yet resolved, the value is None. This is
    # used both to detect symlink loops and to speed up repeated traversals of
    # the same links.
    seen: dict[S, S | None] = {}
    # A missing file is an error only when `strict` is true; any other error is one also
    # for `ALLOW_MISSING`.
    missing_raises = isinstance(strict, bool) and strict
    raises = not isinstance(strict, bool) or strict
    while part_count > 0:
        each = rest.pop()
        if each is None:
            # resolved symlink target
            link = rest.pop()
            if link is not None:
                seen[link] = path
            continue
        part_count -= 1
        if len(each) == 0 or each == curdir:
            # current dir
            continue
        if each == pardir:
            # parent dir
            path = path[: path.rindex(sep)] or sep
            continue
        if path == sep:
            newpath = path + each
        else:
            newpath = path + sep + each
        fields = _typy.stat(_text(newpath), False)
        if len(fields) == 1:
            if raises and (missing_raises or fields[0] != _ENOENT):
                _raise_errno(fields[0], newpath)
            path = newpath
            continue
        if not _is_kind(fields[0], _S_IFLNK):
            if (
                raises
                and (part_count > 0 or trailing_sep)
                and not _is_kind(fields[0], _S_IFDIR)
            ):
                _raise_errno(_ENOTDIR, newpath)
            path = newpath
            continue
        if newpath in seen:
            # Already seen this path
            cached = seen[newpath]
            if cached is not None:
                # use cached value
                path = cached
                continue
            # The symlink is not resolved, so we must have a symlink loop.
            if raises:
                _raise_errno(_ELOOP, newpath)
            path = newpath
            continue
        try:
            target = _link(newpath)
        except FileNotFoundError:
            if missing_raises:
                raise
            path = newpath
            continue
        except OSError:
            if raises:
                raise
            path = newpath
            continue
        # Resolve the symbolic link
        if target.startswith(sep):
            # Symlink target is absolute; reset resolved path.
            path = sep
        # Mark this symlink as seen but not fully resolved.
        seen[newpath] = None
        # Push the symlink path onto the stack, and signal its specialness
        # by also pushing None. When these entries are popped, we'll
        # record the fully-resolved symlink target in the 'seen' mapping.
        rest.append(newpath)
        rest.append(None)
        # Push the unresolved symlink target parts onto the stack.
        parts = target.split(sep)
        for part in reversed(parts):
            rest.append(part)
        part_count += len(parts)
    return path


def relpath[S: (str, bytes)](path: S | PathLike[S], start: S | PathLike[S] | None = None) -> S:
    """Return a relative version of a path"""
    text = fspath(path)
    if len(text) == 0:
        raise ValueError("no path specified")
    if isinstance(text, bytes):
        curdir = b"."
        sep = b"/"
        pardir = b".."
    else:
        curdir = "."
        sep = "/"
        pardir = ".."
    origin = curdir
    if start is not None:
        origin = fspath(start)
    start_tail = abspath(origin).lstrip(sep)
    path_tail = abspath(text).lstrip(sep)
    start_list: list[S] = []
    if len(start_tail) > 0:
        start_list = start_tail.split(sep)
    path_list: list[S] = []
    if len(path_tail) > 0:
        path_list = path_tail.split(sep)
    # Work out how much of the filepath is shared by start and path.
    i = 0
    for left, right in zip(start_list, path_list):
        if left != right:
            break
        i += 1
    rel_list = [pardir] * (len(start_list) - i) + path_list[i:]
    if len(rel_list) == 0:
        return curdir
    return sep.join(rel_list)


# Return the longest common sub-path of the sequence of paths given as input.
# The paths are not normalized before comparing them (this is the
# responsibility of the caller). Any trailing separator is stripped from the
# returned path.


def commonpath[S: (str, bytes)](paths: Iterable[S]) -> S:
    """Given a sequence of path names, returns the longest common sub-path."""
    values = list(paths)
    if len(values) == 0:
        raise ValueError("commonpath() arg is an empty sequence")
    if isinstance(values[0], bytes):
        sep = b"/"
        curdir = b"."
    else:
        sep = "/"
        curdir = "."
    absolute = values[0].startswith(sep)
    for each in values:
        if each.startswith(sep) != absolute:
            raise ValueError("Can't mix absolute and relative paths")
    split_paths = [
        [part for part in each.split(sep) if len(part) > 0 and part != curdir]
        for each in values
    ]
    s1 = min(split_paths)
    s2 = max(split_paths)
    common = s1
    for i in range(len(s1)):
        if s1[i] != s2[i]:
            common = s1[:i]
            break
    prefix = sep if absolute else sep[:0]
    return prefix + sep.join(common)
