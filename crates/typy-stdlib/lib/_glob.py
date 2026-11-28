"""The shell patterns of `pathlib`'s `glob`, `rglob` and `match` (LIB-35).

It is the part of CPython's `glob` and `fnmatch` that `pathlib` calls, in typed Python:
`translate` writes a pattern as a regular expression, and `selector` makes the steps that
walk a directory tree for `glob`, each step a class whose `select` yields the paths of
its part, as CPython's selector functions do, in the order the directories list them.
"""

from __future__ import annotations

import os
import re
from collections.abc import Iterator

import _typy

__all__ = ["Selector", "compile_pattern", "has_magic", "selector"]

_MAGIC = re.compile("([*?[])")
_SET_OPERATIONS = re.compile(r"([&~|])")
_SPECIAL_PARTS = ("", ".", "..")
_S_IFMT = 0o170000
_S_IFDIR = 0o040000
# Compiled patterns are kept, as CPython's cache of 512 keeps them.
_MAXCACHE = 512
_compiled: dict[tuple[str, bool, bool], re.Pattern[str]] = {}


def has_magic(part: str) -> bool:
    """Returns whether a part of a pattern has a wildcard."""
    return _MAGIC.search(part) is not None


def _fnmatch_translate(pattern: str, star: str, question_mark: str) -> list[str]:
    """Returns the regular expression of each piece of a shell pattern, as `fnmatch` does."""
    pieces: list[str] = []
    index = 0
    size = len(pattern)
    while index < size:
        char = pattern[index]
        index += 1
        if char == "*":
            pieces.append(star)
            # Consecutive stars match as one.
            while index < size and pattern[index] == "*":
                index += 1
        elif char == "?":
            pieces.append(question_mark)
        elif char == "[":
            end = index
            if end < size and pattern[end] == "!":
                end += 1
            if end < size and pattern[end] == "]":
                end += 1
            while end < size and pattern[end] != "]":
                end += 1
            if end >= size:
                pieces.append("\\[")
                continue
            stuff = pattern[index:end]
            if "-" not in stuff:
                stuff = stuff.replace("\\", r"\\")
            else:
                chunks: list[str] = []
                start = index + 2 if pattern[index] == "!" else index + 1
                while True:
                    start = pattern.find("-", start, end)
                    if start < 0:
                        break
                    chunks.append(pattern[index:start])
                    index = start + 1
                    start = start + 3
                chunk = pattern[index:end]
                if chunk:
                    chunks.append(chunk)
                else:
                    chunks[-1] += "-"
                # An empty range is no regular expression, so it goes.
                position = len(chunks) - 1
                while position > 0:
                    if chunks[position - 1][-1] > chunks[position][0]:
                        chunks[position - 1] = chunks[position - 1][:-1] + chunks[position][1:]
                        del chunks[position]
                    position -= 1
                stuff = "-".join(
                    each.replace("\\", r"\\").replace("-", r"\-") for each in chunks
                )
            index = end + 1
            if not stuff:
                # An empty set matches nothing.
                pieces.append("(?!)")
            elif stuff == "!":
                # A negated empty set matches any character.
                pieces.append(".")
            else:
                stuff = _SET_OPERATIONS.sub(r"\\\1", stuff)
                if stuff[0] == "!":
                    stuff = "^" + stuff[1:]
                elif stuff[0] in ("^", "["):
                    stuff = "\\" + stuff
                pieces.append(f"[{stuff}]")
        else:
            pieces.append(re.escape(char))
    return pieces


def translate(pattern: str, recursive: bool) -> str:
    """Returns the regular expression of a pattern of `/`-separated parts, whose wildcards
    also match names that start with a dot, as `glob.translate` writes it for `pathlib`."""
    any_sep = "/"
    not_sep = "[^/]"
    one_last_segment = f"{not_sep}+"
    one_segment = f"{one_last_segment}{any_sep}"
    any_segments = f"(?:.+{any_sep})?"
    any_last_segments = ".*"
    results: list[str] = []
    parts = re.split(any_sep, pattern)
    last_index = len(parts) - 1
    for index, part in enumerate(parts):
        if part == "*":
            results.append(one_segment if index < last_index else one_last_segment)
        elif recursive and part == "**":
            if index < last_index:
                if parts[index + 1] != "**":
                    results.append(any_segments)
            else:
                results.append(any_last_segments)
        else:
            if part:
                results.extend(_fnmatch_translate(part, f"{not_sep}*", not_sep))
            if index < last_index:
                results.append(any_sep)
    return "(?s:" + "".join(results) + ")\\z"


def compile_pattern(pattern: str, case_sensitive: bool, recursive: bool) -> re.Pattern[str]:
    """Returns the compiled regular expression of a pattern, kept for the next call."""
    key = (pattern, case_sensitive, recursive)
    found = _compiled.get(key)
    if found is not None:
        return found
    flags = 0 if case_sensitive else int(re.IGNORECASE)
    made = re.compile(translate(pattern, recursive), flags)
    if len(_compiled) >= _MAXCACHE:
        _compiled.clear()
    _compiled[key] = made
    return made


def _names(path: str) -> list[str] | None:
    """Returns the names of a directory's entries, or None when it cannot be listed."""
    try:
        listed = _typy.listdir(path if path else ".")
    except OSError:
        return None
    return [each.decode("utf-8", "surrogateescape") for each in listed]


def _join(path: str, name: str) -> str:
    """Returns the path of an entry of a directory, as `os.scandir` writes it."""
    if not path or path.endswith("/"):
        return path + name
    return path + "/" + name


def _is_dir(path: str, follow: bool) -> bool:
    fields = _typy.stat(path, follow)
    return len(fields) > 1 and fields[0] & _S_IFMT == _S_IFDIR


class Selector:
    """A step of a walk: it yields the paths that match the rest of a pattern."""

    def select(self, path: str, exists: bool) -> Iterator[str]:
        """Yields the paths under `path` that match; `exists` says `path` is known to."""
        if exists or os.path.lexists(path):
            yield path


class _Special(Selector):
    """Adds `.`, `..` or an empty part to the path."""

    def __init__(self, part: str, following: Selector) -> None:
        self.part = part
        self.following = following

    def select(self, path: str, exists: bool) -> Iterator[str]:
        yield from self.following.select(path + self.part, exists)


class _Literal(Selector):
    """Adds parts without wildcards to the path."""

    def __init__(self, part: str, following: Selector) -> None:
        self.part = part
        self.following = following

    def select(self, path: str, exists: bool) -> Iterator[str]:
        yield from self.following.select(path + self.part, False)


class _Wildcard(Selector):
    """Yields the entries of a directory whose names match a part with wildcards."""

    def __init__(
        self, match: re.Pattern[str] | None, dir_only: bool, following: Selector
    ) -> None:
        self.match = match
        self.dir_only = dir_only
        self.following = following

    def select(self, path: str, exists: bool) -> Iterator[str]:
        names = _names(path)
        if names is None:
            return
        match = self.match
        for name in names:
            if match is not None and match.match(name) is None:
                continue
            entry = _join(path, name)
            if self.dir_only:
                if not _is_dir(entry, True):
                    continue
                yield from self.following.select(entry + "/", True)
            else:
                yield entry


class _Recursive(Selector):
    """Yields a path and every path under it, filtered by the parts `**` stands among."""

    def __init__(
        self,
        match: re.Pattern[str] | None,
        dir_only: bool,
        follow_symlinks: bool,
        following: Selector,
    ) -> None:
        self.match = match
        self.dir_only = dir_only
        self.follow_symlinks = follow_symlinks
        self.following = following

    def _matches(self, path: str, start: int) -> bool:
        match = self.match
        return match is None or match.match(path, start) is not None

    def select(self, path: str, exists: bool) -> Iterator[str]:
        start = len(path)
        if self._matches(path, start):
            yield from self.following.select(path, exists)
        stack = [path]
        while stack:
            top = stack.pop()
            names = _names(top)
            if names is None:
                continue
            for name in names:
                entry = _join(top, name)
                is_dir = _is_dir(entry, self.follow_symlinks)
                if is_dir or not self.dir_only:
                    held = entry + "/" if self.dir_only else entry
                    if self._matches(entry, start):
                        if self.dir_only:
                            yield from self.following.select(held, True)
                        else:
                            yield held
                    if is_dir:
                        stack.append(held)


def selector(
    parts: list[str],
    case_sensitive: bool,
    case_pedantic: bool,
    recursive: bool,
    follow_symlinks: bool = False,
) -> Selector:
    """Returns the steps that walk a tree for the parts of a pattern, the last part first
    in `parts`, which it takes; a recursive glob reads `**` as any number of parts, and
    goes into the directories symbolic links name only with `follow_symlinks`."""
    if not parts:
        return Selector()
    part = parts.pop()
    if recursive and part == "**":
        while len(parts) > 0 and parts[-1] == "**":
            parts.pop()
        dir_only = len(parts) > 0
        match = None if part == "**" else compile_pattern(part, case_sensitive, True)
        rest = selector(parts, case_sensitive, case_pedantic, recursive, follow_symlinks)
        return _Recursive(match, dir_only, follow_symlinks, rest)
    if part in _SPECIAL_PARTS:
        if len(parts) > 0:
            part += "/"
        rest = selector(parts, case_sensitive, case_pedantic, recursive, follow_symlinks)
        return _Special(part, rest)
    if not case_pedantic and not has_magic(part):
        while len(parts) > 0 and not has_magic(parts[-1]):
            part += "/" + parts.pop()
        if len(parts) > 0:
            part += "/"
        rest = selector(parts, case_sensitive, case_pedantic, recursive, follow_symlinks)
        return _Literal(part, rest)
    match = None if part == "*" else compile_pattern(part, case_sensitive, recursive)
    dir_only = len(parts) > 0
    following = Selector()
    if dir_only:
        following = selector(parts, case_sensitive, case_pedantic, recursive, follow_symlinks)
    return _Wildcard(match, dir_only, following)
