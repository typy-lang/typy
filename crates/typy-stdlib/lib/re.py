"""Regular expressions, as CPython's `re` gives them (LIB-35).

A pattern of `str` matches `str` and one of `bytes` matches `bytes`; `Pattern[S]` and
`Match[S]` are generic over the two. The parser, the compiler and the engine are CPython's,
written in typed Python in the private modules `_re_parser`, `_re_compiler` and
`_re_engine`, so a match, its groups and the errors of a bad pattern are CPython's.
"""

from __future__ import annotations

import sys
from collections.abc import Callable, Iterator, Mapping
from enum import IntFlag
from typing import Any

import _re_engine
from _re_compiler import Compiled, compile_pattern
from _re_constants import (
    SRE_FLAG_ASCII,
    SRE_FLAG_DEBUG,
    SRE_FLAG_DOTALL,
    SRE_FLAG_IGNORECASE,
    SRE_FLAG_LOCALE,
    SRE_FLAG_MULTILINE,
    SRE_FLAG_UNICODE,
    SRE_FLAG_VERBOSE,
    PatternError,
    error,
)
from _re_parser import parse_template

__all__ = [
    "match",
    "fullmatch",
    "search",
    "sub",
    "subn",
    "split",
    "findall",
    "finditer",
    "compile",
    "purge",
    "escape",
    "error",
    "Pattern",
    "Match",
    "A",
    "I",
    "L",
    "M",
    "S",
    "X",
    "U",
    "ASCII",
    "IGNORECASE",
    "LOCALE",
    "MULTILINE",
    "DOTALL",
    "VERBOSE",
    "UNICODE",
    "NOFLAG",
    "RegexFlag",
    "PatternError",
]


class RegexFlag(IntFlag):
    """The flags of a pattern, which combine with `|`."""

    NOFLAG = 0
    ASCII = 256
    A = 256
    IGNORECASE = 2
    I = 2
    LOCALE = 4
    L = 4
    UNICODE = 32
    U = 32
    MULTILINE = 8
    M = 8
    DOTALL = 16
    S = 16
    VERBOSE = 64
    X = 64
    DEBUG = 128

    def __repr__(self) -> str:
        value = self.value
        if value == 0:
            return "re.NOFLAG"
        names: list[str] = []
        remaining = value
        for member in RegexFlag:
            if value & member.value:
                names.append("re." + str(member.name))
                remaining &= ~member.value
        if not names:
            return f"re.RegexFlag({value})"
        if remaining:
            names.append(hex(remaining))
        return "|".join(names)

    def __str__(self) -> str:
        return self.__repr__()


A = RegexFlag.A
ASCII = RegexFlag.ASCII
DEBUG = RegexFlag.DEBUG
I = RegexFlag.I
IGNORECASE = RegexFlag.IGNORECASE
L = RegexFlag.L
LOCALE = RegexFlag.LOCALE
M = RegexFlag.M
MULTILINE = RegexFlag.MULTILINE
S = RegexFlag.S
DOTALL = RegexFlag.DOTALL
X = RegexFlag.X
VERBOSE = RegexFlag.VERBOSE
U = RegexFlag.U
UNICODE = RegexFlag.UNICODE
NOFLAG = RegexFlag.NOFLAG


def _text_of[T: (str, bytes)](value: T) -> str:
    """Returns the text the engine reads: a `str` as it is, `bytes` decoded as latin-1."""
    if isinstance(value, str):
        return value
    return value.decode("latin-1")


def _like[T: (str, bytes)](text: str, model: T) -> T:
    """Returns text the engine made as a value of the type of `model`."""
    if isinstance(model, bytes):
        return text.encode("latin-1")
    return text


def _flag_names(flags: int, isbytes: bool) -> str:
    """Returns the flags of a pattern as the repr of `Pattern` shows them."""
    if not isbytes and (flags & (SRE_FLAG_LOCALE | SRE_FLAG_UNICODE | SRE_FLAG_ASCII)) == (
        SRE_FLAG_UNICODE
    ):
        flags &= ~SRE_FLAG_UNICODE
    names: list[str] = []
    for name, value in (
        ("re.IGNORECASE", SRE_FLAG_IGNORECASE),
        ("re.LOCALE", SRE_FLAG_LOCALE),
        ("re.MULTILINE", SRE_FLAG_MULTILINE),
        ("re.DOTALL", SRE_FLAG_DOTALL),
        ("re.UNICODE", SRE_FLAG_UNICODE),
        ("re.VERBOSE", SRE_FLAG_VERBOSE),
        ("re.DEBUG", SRE_FLAG_DEBUG),
        ("re.ASCII", SRE_FLAG_ASCII),
    ):
        if flags & value:
            names.append(name)
            flags &= ~value
    if flags:
        names.append(f"0x{flags:x}")
    return "|".join(names)


class _Template[T: (str, bytes)]:
    """A replacement template of `sub`: its literals and the groups between them."""

    def __init__(self, literals: list[T], references: list[int]) -> None:
        self.literals = literals
        self.references = references


# The default `endpos` is `sys.maxsize` of the 64-bit systems TyPy builds for, written as a
# constant since a default is one.

# A pattern keeps this many templates before it forgets them, as CPython's cache does.
_MAXTEMPLATES = 512


class Pattern[T: (str, bytes)]:
    """A compiled regular expression."""

    def __init__(self, pattern: T, compiled: Compiled) -> None:
        self._pattern = pattern
        self._compiled = compiled
        self._isbytes = isinstance(pattern, bytes)
        self._templates: dict[T, _Template[T]] = {}

    @property
    def pattern(self) -> T:
        return self._pattern

    @property
    def flags(self) -> int:
        return self._compiled.flags

    @property
    def groups(self) -> int:
        return self._compiled.groups

    @property
    def groupindex(self) -> Mapping[str, int]:
        return dict(self._compiled.groupindex)

    def _state(self, string: T, pos: int, endpos: int) -> _re_engine.State:
        return _re_engine.State(_text_of(string), self._compiled.groups + 1, pos, endpos)

    def match(self, string: T, pos: int = 0, endpos: int = 9223372036854775807) -> Match[T] | None:
        """Returns the match at the start of the string, or None."""
        state = self._state(string, pos, endpos)
        state.ptr = state.start
        if not _re_engine.match(state, self._compiled.code):
            return None
        return Match(self, string, state)

    def fullmatch(self, string: T, pos: int = 0, endpos: int = 9223372036854775807) -> Match[T] | None:
        """Returns the match of the whole string, or None."""
        state = self._state(string, pos, endpos)
        state.ptr = state.start
        state.match_all = True
        if not _re_engine.match(state, self._compiled.code):
            return None
        return Match(self, string, state)

    def search(self, string: T, pos: int = 0, endpos: int = 9223372036854775807) -> Match[T] | None:
        """Returns the first match anywhere in the string, or None."""
        state = self._state(string, pos, endpos)
        if not _re_engine.search(state, self._compiled.code):
            return None
        return Match(self, string, state)

    def findall(self, string: T, pos: int = 0, endpos: int = 9223372036854775807) -> list[Any]:
        """Returns every match that does not overlap another: the text, the one group, or a
        tuple of the groups."""
        state = self._state(string, pos, endpos)
        groups = self._compiled.groups
        found: list[Any] = []
        while state.start <= state.end:
            state.reset()
            state.ptr = state.start
            if not _re_engine.search(state, self._compiled.code):
                break
            if groups == 0:
                found.append(string[state.start : state.ptr])
            elif groups == 1:
                found.append(_state_group(state, 1, string))
            else:
                found.append(tuple(_state_group(state, index, string) for index in range(1, groups + 1)))
            state.must_advance = state.ptr == state.start
            state.start = state.ptr
        return found

    def finditer(
        self, string: T, pos: int = 0, endpos: int = 9223372036854775807
    ) -> Iterator[Match[T]]:
        """Returns an iterator of the matches that do not overlap each other."""
        state = self._state(string, pos, endpos)
        code = self._compiled.code
        while True:
            state.reset()
            state.ptr = state.start
            if not _re_engine.search(state, code):
                return
            yield Match(self, string, state)
            state.must_advance = state.ptr == state.start
            state.start = state.ptr

    def split(self, string: T, maxsplit: int = 0) -> list[Any]:
        """Returns the parts of the string between matches, with the groups of each."""
        state = self._state(string, 0, sys.maxsize)
        groups = self._compiled.groups
        parts: list[Any] = []
        count = 0
        last = state.start
        while not maxsplit or count < maxsplit:
            state.reset()
            state.ptr = state.start
            if not _re_engine.search(state, self._compiled.code):
                break
            parts.append(string[last : state.start])
            for index in range(1, groups + 1):
                parts.append(_state_group_or_none(state, index, string))
            count += 1
            state.must_advance = state.ptr == state.start
            last = state.ptr
            state.start = state.ptr
        parts.append(string[last : state.endpos])
        return parts

    def _template(self, repl: T) -> _Template[T]:
        template = self._templates.get(repl)
        if template is not None:
            return template
        literals, references = parse_template(
            _text_of(repl),
            repl,
            not self._isbytes,
            self._compiled.groups,
            self._compiled.groupindex,
        )
        template = _Template([_like(literal, repl) for literal in literals], references)
        if len(self._templates) >= _MAXTEMPLATES:
            self._templates.clear()
        self._templates[repl] = template
        return template

    def _subx(
        self, repl: T | Callable[[Match[T]], T], string: T, count: int
    ) -> tuple[T, int]:
        literal: T = string[:0]
        template: _Template[T] | None = None
        function: Callable[[Match[T]], T] | None = None
        if isinstance(repl, (str, bytes)):
            if "\\" in _text_of(repl):
                template = self._template(repl)
                if not template.references:
                    literal = template.literals[0]
                    template = None
            else:
                literal = repl
        else:
            function = repl
        state = self._state(string, 0, sys.maxsize)
        parts: list[T] = []
        done = 0
        last = 0
        while not count or done < count:
            state.reset()
            state.ptr = state.start
            if not _re_engine.search(state, self._compiled.code):
                break
            begin = state.start
            finish = state.ptr
            if last < begin:
                parts.append(string[last:begin])
            if function is not None:
                parts.append(function(Match(self, string, state)))
            elif template is not None:
                parts.append(_expand(template, Match(self, string, state)))
            else:
                parts.append(literal)
            last = finish
            done += 1
            state.must_advance = state.ptr == state.start
            state.start = state.ptr
        if last < state.endpos:
            parts.append(string[last : state.endpos])
        return (string[:0].join(parts), done)

    def sub(self, repl: T | Callable[[Match[T]], T], string: T, count: int = 0) -> T:
        """Returns the string with each match, up to `count` of them, replaced by `repl`."""
        return self._subx(repl, string, count)[0]

    def subn(
        self, repl: T | Callable[[Match[T]], T], string: T, count: int = 0
    ) -> tuple[T, int]:
        """Returns what `sub` gives and how many replacements it made."""
        return self._subx(repl, string, count)

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Pattern):
            return False
        if other is self:
            return True
        mine = self._compiled
        theirs = other._compiled
        return (
            mine.flags == theirs.flags
            and self._isbytes == other._isbytes
            and mine.code == theirs.code
            and self._pattern == other._pattern
        )

    def __copy__(self) -> Pattern[T]:
        return self

    def __deepcopy__(self, memo: dict[int, Any]) -> Pattern[T]:
        return self

    def __hash__(self) -> int:
        compiled = self._compiled
        return (
            hash(self._pattern)
            ^ hash(tuple(compiled.code))
            ^ compiled.flags
            ^ int(self._isbytes)
            ^ len(compiled.code)
        )

    def __repr__(self) -> str:
        shown = repr(self._pattern)[:200]
        flags = _flag_names(self._compiled.flags, self._isbytes)
        if flags:
            return f"re.compile({shown}, {flags})"
        return f"re.compile({shown})"


def _state_group[T: (str, bytes)](state: _re_engine.State, index: int, string: T) -> T:
    """Returns the text group `index` matched in the last search, or empty."""
    mark = (index - 1) * 2
    if mark >= state.lastmark or state.mark[mark] < 0 or state.mark[mark + 1] < 0:
        return string[:0]
    return string[state.mark[mark] : state.mark[mark + 1]]


def _state_group_or_none[T: (str, bytes)](
    state: _re_engine.State, index: int, string: T
) -> T | None:
    """Returns the text group `index` matched in the last search, or None."""
    mark = (index - 1) * 2
    if mark >= state.lastmark or state.mark[mark] < 0 or state.mark[mark + 1] < 0:
        return None
    return string[state.mark[mark] : state.mark[mark + 1]]


def _expand[T: (str, bytes)](template: _Template[T], found: Match[T]) -> T:
    """Returns a template with each group reference replaced by what the group matched."""
    literals = template.literals
    parts: list[T] = [literals[0]]
    for position, index in enumerate(template.references):
        if index >= found.re.groups + 1:
            raise IndexError("no such group")
        item = found._slice(index)
        if item is not None:
            parts.append(item)
        parts.append(literals[position + 1])
    return literals[0][:0].join(parts)


class Match[T: (str, bytes)]:
    """A match of a pattern: where it is, and what its groups matched."""

    def __init__(self, pattern: Pattern[T], string: T, state: _re_engine.State) -> None:
        groups = pattern.groups
        marks = [state.start, state.ptr]
        for mark in range(0, groups * 2, 2):
            if (
                mark + 1 <= state.lastmark
                and state.mark[mark] >= 0
                and state.mark[mark + 1] >= 0
            ):
                marks.append(state.mark[mark])
                marks.append(state.mark[mark + 1])
            else:
                marks.append(-1)
                marks.append(-1)
        self._pattern = pattern
        self._string = string
        self._marks = marks
        self._pos = state.pos
        self._endpos = state.endpos
        self._lastindex = state.lastindex

    def __copy__(self) -> Match[T]:
        return self

    def __deepcopy__(self, memo: dict[int, Any]) -> Match[T]:
        return self

    @property
    def pos(self) -> int:
        return self._pos

    @property
    def endpos(self) -> int:
        return self._endpos

    @property
    def lastindex(self) -> int | None:
        if self._lastindex >= 0:
            return self._lastindex
        return None

    @property
    def lastgroup(self) -> str | None:
        indexgroup = self._pattern._compiled.indexgroup
        if 0 <= self._lastindex < len(indexgroup):
            return indexgroup[self._lastindex]
        return None

    @property
    def string(self) -> T:
        return self._string

    @property
    def re(self) -> Pattern[T]:
        return self._pattern

    @property
    def regs(self) -> tuple[tuple[int, int], ...]:
        marks = self._marks
        return tuple((marks[index], marks[index + 1]) for index in range(0, len(marks), 2))

    def _index(self, group: int | str) -> int:
        """Returns the number of a group given by number or name."""
        index = -1
        if isinstance(group, int):
            index = group
        else:
            found = self._pattern._compiled.groupindex.get(group)
            if found is not None:
                index = found
        if index < 0 or index * 2 >= len(self._marks):
            raise IndexError("no such group")
        return index

    def _slice(self, index: int) -> T | None:
        begin = self._marks[index * 2]
        if begin < 0:
            return None
        return self._string[begin : self._marks[index * 2 + 1]]

    def expand(self, template: T) -> T:
        """Returns the template with each group reference replaced by its group."""
        return _expand(self._pattern._template(template), self)

    def group(self, *groups: str | int) -> Any:
        """Returns what a group matched, or a tuple of several groups."""
        if not groups:
            return self._slice(0)
        if len(groups) == 1:
            return self._slice(self._index(groups[0]))
        return tuple(self._slice(self._index(group)) for group in groups)

    def __getitem__(self, group: int | str, /) -> Any:
        return self._slice(self._index(group))

    def groups(self, default: Any = None) -> tuple[Any, ...]:
        """Returns what each group matched, `default` for a group that did not match."""
        found: list[Any] = []
        for index in range(1, len(self._marks) // 2):
            item = self._slice(index)
            found.append(default if item is None else item)
        return tuple(found)

    def groupdict(self, default: Any = None) -> dict[str, Any]:
        """Returns what each named group matched, `default` for one that did not."""
        found: dict[str, Any] = {}
        for name, index in self._pattern._compiled.groupindex.items():
            item = self._slice(index)
            found[name] = default if item is None else item
        return found

    def start(self, group: int | str = 0, /) -> int:
        """Returns where a group's match starts, or -1."""
        return self._marks[self._index(group) * 2]

    def end(self, group: int | str = 0, /) -> int:
        """Returns where a group's match ends, or -1."""
        return self._marks[self._index(group) * 2 + 1]

    def span(self, group: int | str = 0, /) -> tuple[int, int]:
        """Returns where a group's match starts and ends, or (-1, -1)."""
        index = self._index(group)
        return (self._marks[index * 2], self._marks[index * 2 + 1])

    def __repr__(self) -> str:
        whole = self._slice(0)
        shown = repr(whole)[:50]
        return f"<re.Match object; span=({self._marks[0]}, {self._marks[1]}), match={shown}>"


_MAXCACHE = 512

_text_patterns: dict[tuple[str, int], Pattern[str]] = {}
_bytes_patterns: dict[tuple[bytes, int], Pattern[bytes]] = {}


def _compile[T: (str, bytes)](pattern: T | Pattern[T], flags: int) -> Pattern[T]:
    flags = int(flags)
    if isinstance(pattern, Pattern):
        if flags:
            raise ValueError("cannot process flags argument with a compiled pattern")
        return pattern
    if isinstance(pattern, str):
        cached = _text_patterns.get((pattern, flags))
        if cached is not None:
            return cached
        made = Pattern(pattern, compile_pattern(pattern, pattern, True, flags))
        if flags & SRE_FLAG_DEBUG:
            return made
        if len(_text_patterns) >= _MAXCACHE:
            del _text_patterns[next(iter(_text_patterns))]
        _text_patterns[(pattern, flags)] = made
        return made
    found = _bytes_patterns.get((pattern, flags))
    if found is not None:
        return found
    compiled = Pattern(pattern, compile_pattern(pattern.decode("latin-1"), pattern, False, flags))
    if flags & SRE_FLAG_DEBUG:
        return compiled
    if len(_bytes_patterns) >= _MAXCACHE:
        del _bytes_patterns[next(iter(_bytes_patterns))]
    _bytes_patterns[(pattern, flags)] = compiled
    return compiled


def compile[T: (str, bytes)](pattern: T | Pattern[T], flags: int = 0) -> Pattern[T]:
    """Compiles a pattern into a `Pattern`."""
    return _compile(pattern, flags)


def match[T: (str, bytes)](
    pattern: T | Pattern[T], string: T, flags: int = 0
) -> Match[T] | None:
    """Returns the match of the pattern at the start of the string, or None."""
    return _compile(pattern, flags).match(string)


def fullmatch[T: (str, bytes)](
    pattern: T | Pattern[T], string: T, flags: int = 0
) -> Match[T] | None:
    """Returns the match of the pattern over the whole string, or None."""
    return _compile(pattern, flags).fullmatch(string)


def search[T: (str, bytes)](
    pattern: T | Pattern[T], string: T, flags: int = 0
) -> Match[T] | None:
    """Returns the first match of the pattern anywhere in the string, or None."""
    return _compile(pattern, flags).search(string)


def _positional(
    function: str,
    named: str,
    given: tuple[int | None, int | None],
    args: tuple[int, ...],
    least: int,
) -> tuple[int, int | None]:
    """Returns the `count` or `maxsplit` and the flags of a call of `function` that passes
    them by position, `args`, as CPython takes them; raises CPython's `TypeError` for one
    passed twice or for too many."""
    first, flags = given
    if first is not None:
        raise TypeError(f"{function}() got multiple values for argument '{named}'")
    if len(args) > 1:
        if flags is not None:
            raise TypeError(f"{function}() got multiple values for argument 'flags'")
        flags = args[1]
        if len(args) > 2:
            raise TypeError(
                f"{function}() takes from {least} to {least + 2} positional arguments "
                f"but {least + len(args)} were given"
            )
    return args[0], flags


def sub[T: (str, bytes)](
    pattern: T | Pattern[T],
    repl: T | Callable[[Match[T]], T],
    string: T,
    *args: int,
    count: int | None = None,
    flags: int | None = None,
) -> T:
    """Returns the string with each match, up to `count` of them, replaced by `repl`."""
    if args:
        count, flags = _positional("sub", "count", (count, flags), args, 3)
        import warnings

        warnings.warn("'count' is passed as positional argument", DeprecationWarning, stacklevel=2)
    replaced = 0 if count is None else count
    return _compile(pattern, 0 if flags is None else flags).sub(repl, string, replaced)


def subn[T: (str, bytes)](
    pattern: T | Pattern[T],
    repl: T | Callable[[Match[T]], T],
    string: T,
    *args: int,
    count: int | None = None,
    flags: int | None = None,
) -> tuple[T, int]:
    """Returns what `sub` gives and how many replacements it made."""
    if args:
        count, flags = _positional("subn", "count", (count, flags), args, 3)
        import warnings

        warnings.warn("'count' is passed as positional argument", DeprecationWarning, stacklevel=2)
    replaced = 0 if count is None else count
    return _compile(pattern, 0 if flags is None else flags).subn(repl, string, replaced)


def split[T: (str, bytes)](
    pattern: T | Pattern[T],
    string: T,
    *args: int,
    maxsplit: int | None = None,
    flags: int | None = None,
) -> list[Any]:
    """Returns the parts of the string between matches, with the groups of each."""
    if args:
        maxsplit, flags = _positional("split", "maxsplit", (maxsplit, flags), args, 2)
        import warnings

        warnings.warn(
            "'maxsplit' is passed as positional argument", DeprecationWarning, stacklevel=2
        )
    parts = 0 if maxsplit is None else maxsplit
    return _compile(pattern, 0 if flags is None else flags).split(string, parts)


def findall[T: (str, bytes)](pattern: T | Pattern[T], string: T, flags: int = 0) -> list[Any]:
    """Returns every match that does not overlap another."""
    return _compile(pattern, flags).findall(string)


def finditer[T: (str, bytes)](
    pattern: T | Pattern[T], string: T, flags: int = 0
) -> Iterator[Match[T]]:
    """Returns an iterator of the matches that do not overlap each other."""
    return _compile(pattern, flags).finditer(string)


def purge() -> None:
    """Forgets the compiled patterns."""
    _text_patterns.clear()
    _bytes_patterns.clear()


# Each special character, and whitespace, which verbose mode skips, takes a backslash.
_SPECIAL_CHARS = "()[]{}?*+-|^$\\.&~# \t\n\r\v\f"


def escape[T: (str, bytes)](pattern: T) -> T:
    """Returns the pattern with each special character escaped."""
    escaped: list[str] = []
    for char in _text_of(pattern):
        if char in _SPECIAL_CHARS:
            escaped.append("\\")
        escaped.append(char)
    return _like("".join(escaped), pattern)
