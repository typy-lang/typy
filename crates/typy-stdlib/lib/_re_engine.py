"""The engine that runs the compiled code of a regular expression over a text (LIB-35).

It is CPython's `_sre` engine (Modules/_sre/sre_lib.h) written in typed Python: the same
operators, the same order of trials and the same group marks, so a match, its groups and
`lastindex` are CPython's. A backtracking step keeps its context on a list, not on the
call stack, so a long text cannot exhaust the stack. A text of `bytes` arrives decoded as
latin-1, one character for each byte, so the engine reads code points alone.
"""

from __future__ import annotations

from _re_constants import (
    ANY,
    ANY_ALL,
    ASSERT,
    ASSERT_NOT,
    AT,
    AT_BEGINNING,
    AT_BEGINNING_LINE,
    AT_BEGINNING_STRING,
    AT_BOUNDARY,
    AT_END,
    AT_END_LINE,
    AT_END_STRING,
    AT_LOC_BOUNDARY,
    AT_LOC_NON_BOUNDARY,
    AT_NON_BOUNDARY,
    AT_UNI_BOUNDARY,
    AT_UNI_NON_BOUNDARY,
    ATOMIC_GROUP,
    BIGCHARSET,
    BRANCH,
    CATEGORY,
    CATEGORY_DIGIT,
    CATEGORY_LINEBREAK,
    CATEGORY_LOC_NOT_WORD,
    CATEGORY_LOC_WORD,
    CATEGORY_NOT_DIGIT,
    CATEGORY_NOT_LINEBREAK,
    CATEGORY_NOT_SPACE,
    CATEGORY_NOT_WORD,
    CATEGORY_SPACE,
    CATEGORY_UNI_DIGIT,
    CATEGORY_UNI_LINEBREAK,
    CATEGORY_UNI_NOT_DIGIT,
    CATEGORY_UNI_NOT_LINEBREAK,
    CATEGORY_UNI_NOT_SPACE,
    CATEGORY_UNI_NOT_WORD,
    CATEGORY_UNI_SPACE,
    CATEGORY_UNI_WORD,
    CATEGORY_WORD,
    CHARSET,
    FAILURE,
    GROUPREF,
    GROUPREF_EXISTS,
    GROUPREF_IGNORE,
    GROUPREF_LOC_IGNORE,
    GROUPREF_UNI_IGNORE,
    IN,
    IN_IGNORE,
    IN_LOC_IGNORE,
    IN_UNI_IGNORE,
    INFO,
    JUMP,
    LITERAL,
    LITERAL_IGNORE,
    LITERAL_LOC_IGNORE,
    LITERAL_UNI_IGNORE,
    MARK,
    MAX_UNTIL,
    MAXREPEAT,
    MIN_REPEAT_ONE,
    MIN_UNTIL,
    NEGATE,
    NOT_LITERAL,
    NOT_LITERAL_IGNORE,
    NOT_LITERAL_LOC_IGNORE,
    NOT_LITERAL_UNI_IGNORE,
    POSSESSIVE_REPEAT,
    POSSESSIVE_REPEAT_ONE,
    RANGE,
    RANGE_UNI_IGNORE,
    REPEAT,
    REPEAT_ONE,
    SRE_INFO_CHARSET,
    SRE_INFO_LITERAL,
    SRE_INFO_PREFIX,
    SUCCESS,
)

__all__ = [
    "State",
    "ascii_iscased",
    "ascii_tolower",
    "match",
    "search",
    "unicode_iscased",
    "unicode_tolower",
]

# Where the loop of `_match` goes next: into a new context, to the next operator, back to
# the context that made the current one, or, from 1 up, to the step of the operator that
# made a context, which reads what that context gave.
_ENTRANCE = -3
_DISPATCH = -2
_EXIT = -1
_JUMP_MAX_UNTIL_1 = 1
_JUMP_MAX_UNTIL_2 = 2
_JUMP_MAX_UNTIL_3 = 3
_JUMP_MIN_UNTIL_1 = 4
_JUMP_MIN_UNTIL_2 = 5
_JUMP_MIN_UNTIL_3 = 6
_JUMP_REPEAT = 7
_JUMP_REPEAT_ONE_1 = 8
_JUMP_REPEAT_ONE_2 = 9
_JUMP_MIN_REPEAT_ONE = 10
_JUMP_BRANCH = 11
_JUMP_ASSERT = 12
_JUMP_ASSERT_NOT = 13
_JUMP_POSS_REPEAT_1 = 14
_JUMP_POSS_REPEAT_2 = 15
_JUMP_ATOMIC_GROUP = 16

# The characters `str.splitlines` breaks at, which the category of line breaks of str
# patterns holds.
_LINE_BREAKS = (0x0A, 0x0B, 0x0C, 0x0D, 0x1C, 0x1D, 0x1E, 0x85, 0x2028, 0x2029)


def _ascii_digit(ch: int) -> bool:
    return 48 <= ch <= 57


def _ascii_space(ch: int) -> bool:
    return ch == 32 or 9 <= ch <= 13


def _ascii_word(ch: int) -> bool:
    return 97 <= ch <= 122 or 65 <= ch <= 90 or 48 <= ch <= 57 or ch == 95


def _unicode_word(ch: int) -> bool:
    if ch < 128:
        return _ascii_word(ch)
    return chr(ch).isalnum()


def _unicode_digit(ch: int) -> bool:
    if ch < 128:
        return _ascii_digit(ch)
    return chr(ch).isdecimal()


def _unicode_space(ch: int) -> bool:
    if ch < 128:
        return _ascii_space(ch) or 28 <= ch <= 31
    return chr(ch).isspace()


def ascii_tolower(ch: int) -> int:
    """Returns the lowercase of an ASCII letter, and any other character as it is."""
    if 65 <= ch <= 90:
        return ch + 32
    return ch


def _ascii_toupper(ch: int) -> int:
    if 97 <= ch <= 122:
        return ch - 32
    return ch


def ascii_iscased(ch: int) -> bool:
    """Returns whether `ch` is an ASCII letter."""
    return 65 <= ch <= 90 or 97 <= ch <= 122


def unicode_tolower(ch: int) -> int:
    """Returns the lowercase of a character: the first of the characters `str.lower` gives."""
    if ch < 128:
        return ascii_tolower(ch)
    return ord(chr(ch).lower()[0])


def _unicode_toupper(ch: int) -> int:
    if ch < 128:
        return _ascii_toupper(ch)
    return ord(chr(ch).upper()[0])


def unicode_iscased(ch: int) -> bool:
    """Returns whether a character has another case."""
    return ch != unicode_tolower(ch) or ch != _unicode_toupper(ch)


def _category(category: int, ch: int) -> bool:
    if category == CATEGORY_DIGIT:
        return _ascii_digit(ch)
    if category == CATEGORY_NOT_DIGIT:
        return not _ascii_digit(ch)
    if category == CATEGORY_SPACE:
        return _ascii_space(ch)
    if category == CATEGORY_NOT_SPACE:
        return not _ascii_space(ch)
    if category == CATEGORY_WORD or category == CATEGORY_LOC_WORD:
        return _ascii_word(ch)
    if category == CATEGORY_NOT_WORD or category == CATEGORY_LOC_NOT_WORD:
        return not _ascii_word(ch)
    if category == CATEGORY_LINEBREAK:
        return ch == 10
    if category == CATEGORY_NOT_LINEBREAK:
        return ch != 10
    if category == CATEGORY_UNI_DIGIT:
        return _unicode_digit(ch)
    if category == CATEGORY_UNI_NOT_DIGIT:
        return not _unicode_digit(ch)
    if category == CATEGORY_UNI_SPACE:
        return _unicode_space(ch)
    if category == CATEGORY_UNI_NOT_SPACE:
        return not _unicode_space(ch)
    if category == CATEGORY_UNI_WORD:
        return _unicode_word(ch)
    if category == CATEGORY_UNI_NOT_WORD:
        return not _unicode_word(ch)
    if category == CATEGORY_UNI_LINEBREAK:
        return ch in _LINE_BREAKS
    if category == CATEGORY_UNI_NOT_LINEBREAK:
        return ch not in _LINE_BREAKS
    return False


def _locale_ignored(pattern: int, ch: int) -> bool:
    # The C library's locale cases are ASCII's for the locales a program runs in: "C" and
    # those of UTF-8, where no single byte above 127 is a letter.
    return ch == pattern or ascii_tolower(ch) == pattern or _ascii_toupper(ch) == pattern


def _in_charset(code: list[int], index: int, ch: int) -> bool:
    """Returns whether `ch` is in the set whose code starts at `index`."""
    ok = True
    while True:
        op = code[index]
        index += 1
        if op == FAILURE:
            return not ok
        if op == LITERAL:
            if ch == code[index]:
                return ok
            index += 1
        elif op == CATEGORY:
            if _category(code[index], ch):
                return ok
            index += 1
        elif op == CHARSET:
            if ch < 256 and (code[index + (ch >> 5)] & (1 << (ch & 31))) != 0:
                return ok
            index += 8
        elif op == RANGE:
            if code[index] <= ch <= code[index + 1]:
                return ok
            index += 2
        elif op == RANGE_UNI_IGNORE:
            if code[index] <= ch <= code[index + 1]:
                return ok
            upper = _unicode_toupper(ch)
            if code[index] <= upper <= code[index + 1]:
                return ok
            index += 2
        elif op == NEGATE:
            ok = not ok
        elif op == BIGCHARSET:
            count = code[index]
            index += 1
            block = -1
            if ch < 0x10000:
                # The block numbers are bytes packed four to a word, the first lowest.
                high = ch >> 8
                block = (code[index + (high >> 2)] >> ((high & 3) * 8)) & 0xFF
            index += 64
            if block >= 0:
                bit = block * 256 + (ch & 255)
                if code[index + (bit >> 5)] & (1 << (bit & 31)):
                    return ok
            index += count * 8
        else:
            return False


def _in_charset_locale(code: list[int], index: int, ch: int) -> bool:
    """Returns whether either locale case of `ch` is in the set at `index`."""
    lower = ascii_tolower(ch)
    upper = _ascii_toupper(ch)
    if upper == lower:
        return _in_charset(code, index, lower)
    ok = True
    while True:
        op = code[index]
        index += 1
        if op == FAILURE:
            return not ok
        if op == LITERAL:
            if lower == code[index] or upper == code[index]:
                return ok
            index += 1
        elif op == CATEGORY:
            if _category(code[index], lower) or _category(code[index], upper):
                return ok
            index += 1
        elif op == CHARSET:
            if lower < 256 and (code[index + (lower >> 5)] & (1 << (lower & 31))) != 0:
                return ok
            if upper < 256 and (code[index + (upper >> 5)] & (1 << (upper & 31))) != 0:
                return ok
            index += 8
        elif op == RANGE:
            if code[index] <= lower <= code[index + 1]:
                return ok
            if code[index] <= upper <= code[index + 1]:
                return ok
            index += 2
        elif op == NEGATE:
            ok = not ok
        else:
            return False


class _Repeat:
    """The count and the last position of a repeat that MAX_UNTIL or MIN_UNTIL steps."""

    def __init__(self, pattern: int, previous: _Repeat | None) -> None:
        self.count = -1
        self.pattern = pattern
        self.previous = previous
        self.last_ptr = -1


class State:
    """What a search or a match keeps: the text, the bounds and the group marks."""

    def __init__(self, text: str, groups: int, pos: int, endpos: int) -> None:
        length = len(text)
        pos = min(max(pos, 0), length)
        endpos = min(max(endpos, 0), length)
        self.text = text
        self.pos = pos
        self.endpos = endpos
        self.start = pos
        self.end = endpos
        self.ptr = pos
        self.mark: list[int] = [-1] * (groups * 2)
        self.lastmark = -1
        self.lastindex = -1
        self.repeat: _Repeat | None = None
        self.match_all = False
        self.must_advance = False
        self.data: list[int] = []

    def reset(self) -> None:
        """Forgets the marks of the last trial."""
        self.lastmark = -1
        self.lastindex = -1
        self.repeat = None
        self.data.clear()


class _Context:
    """One level of the backtracking: where an operator stands and what it saves."""

    def __init__(self, toplevel: bool, jump: int) -> None:
        self.count = 0
        self.literal = 0
        self.repeat: _Repeat | None = None
        self.lastmark = -1
        self.lastindex = -1
        self.pattern = 0
        self.ptr = 0
        self.toplevel = toplevel
        self.jump = jump
        # Whether a loop of trials made its first context, so a return to it reads a result.
        self.jump_started = False


def _mark_push(state: State, lastmark: int) -> None:
    if lastmark >= 0:
        data = state.data
        mark = state.mark
        for index in range(lastmark + 1):
            data.append(mark[index])


def _mark_pop(state: State, lastmark: int, discard: bool) -> None:
    if lastmark >= 0:
        data = state.data
        mark = state.mark
        base = len(data) - (lastmark + 1)
        for index in range(lastmark + 1):
            mark[index] = data[base + index]
        if discard:
            del data[base:]


def _mark_discard(state: State, lastmark: int) -> None:
    if lastmark >= 0:
        del state.data[len(state.data) - (lastmark + 1) :]


def _at(state: State, ptr: int, at: int) -> bool:
    """Returns whether position `ptr` is the position `at` names."""
    text = state.text
    end = state.end
    if at == AT_BEGINNING or at == AT_BEGINNING_STRING:
        return ptr == 0
    if at == AT_BEGINNING_LINE:
        return ptr == 0 or ord(text[ptr - 1]) == 10
    if at == AT_END:
        return (end - ptr == 1 and ord(text[ptr]) == 10) or ptr == end
    if at == AT_END_LINE:
        return ptr == end or ord(text[ptr]) == 10
    if at == AT_END_STRING:
        return ptr == end
    if at == AT_BOUNDARY or at == AT_NON_BOUNDARY or at == AT_LOC_BOUNDARY or (
        at == AT_LOC_NON_BOUNDARY
    ):
        before = ptr > 0 and _ascii_word(ord(text[ptr - 1]))
        here = ptr < end and _ascii_word(ord(text[ptr]))
        if at == AT_BOUNDARY or at == AT_LOC_BOUNDARY:
            return before != here
        return before == here
    if at == AT_UNI_BOUNDARY or at == AT_UNI_NON_BOUNDARY:
        before = ptr > 0 and _unicode_word(ord(text[ptr - 1]))
        here = ptr < end and _unicode_word(ord(text[ptr]))
        if at == AT_UNI_BOUNDARY:
            return before != here
        return before == here
    return False


def _count(state: State, code: list[int], pattern: int, maxcount: int) -> int:
    """Returns how many times, up to `maxcount`, the one-character item at `pattern` matches
    from `state.ptr` on."""
    text = state.text
    start = state.ptr
    ptr = start
    end = state.end
    if maxcount < end - ptr and maxcount != MAXREPEAT:
        end = ptr + maxcount
    op = code[pattern]
    if op == IN:
        while ptr < end and _in_charset(code, pattern + 2, ord(text[ptr])):
            ptr += 1
    elif op == ANY:
        while ptr < end and ord(text[ptr]) != 10:
            ptr += 1
    elif op == ANY_ALL:
        ptr = end
    elif op == LITERAL:
        literal = code[pattern + 1]
        while ptr < end and ord(text[ptr]) == literal:
            ptr += 1
    elif op == LITERAL_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and ascii_tolower(ord(text[ptr])) == literal:
            ptr += 1
    elif op == LITERAL_UNI_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and unicode_tolower(ord(text[ptr])) == literal:
            ptr += 1
    elif op == LITERAL_LOC_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and _locale_ignored(literal, ord(text[ptr])):
            ptr += 1
    elif op == NOT_LITERAL:
        literal = code[pattern + 1]
        while ptr < end and ord(text[ptr]) != literal:
            ptr += 1
    elif op == NOT_LITERAL_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and ascii_tolower(ord(text[ptr])) != literal:
            ptr += 1
    elif op == NOT_LITERAL_UNI_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and unicode_tolower(ord(text[ptr])) != literal:
            ptr += 1
    elif op == NOT_LITERAL_LOC_IGNORE:
        literal = code[pattern + 1]
        while ptr < end and not _locale_ignored(literal, ord(text[ptr])):
            ptr += 1
    else:
        # Another one-character item, such as a set that ignores case, runs as code of its
        # own, one character at a time.
        while state.ptr < end:
            if not _match(state, code, pattern, False):
                break
        return state.ptr - start
    return ptr - start


def _group_equal(state: State, group: int, ptr: int, fold: int) -> int:
    """Returns where the text from `ptr` on ends that equals the text group `group` matched,
    with the case folding `fold` names, or -1 when it differs or the group has no match."""
    groupref = group * 2
    if groupref >= state.lastmark:
        return -1
    begin = state.mark[groupref]
    finish = state.mark[groupref + 1]
    if begin < 0 or finish < 0 or finish < begin:
        return -1
    text = state.text
    end = state.end
    while begin < finish:
        if ptr >= end:
            return -1
        here = ord(text[ptr])
        there = ord(text[begin])
        if fold == 1:
            here = ascii_tolower(here)
            there = ascii_tolower(there)
        elif fold == 2:
            here = unicode_tolower(here)
            there = unicode_tolower(there)
        elif fold == 3:
            here = ascii_tolower(here)
            there = ascii_tolower(there)
        if here != there:
            return -1
        begin += 1
        ptr += 1
    return ptr


def match(state: State, code: list[int]) -> bool:
    """Returns whether the code matches at `state.ptr`; on success `state.ptr` is the end of
    the match and the marks hold its groups."""
    return _match(state, code, 0, True)


def _match(state: State, code: list[int], start: int, toplevel: bool) -> bool:
    end = state.end
    text = state.text
    parents: list[_Context] = []
    ctx = _Context(toplevel, 0)
    pattern = start
    ptr = state.ptr
    ret = False
    mode = _ENTRANCE
    while True:
        if mode == _ENTRANCE:
            ptr = state.ptr
            if code[pattern] == INFO:
                if code[pattern + 3] != 0 and end - ptr < code[pattern + 3]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern + 1] + 1
            mode = _DISPATCH
            continue

        if mode == _DISPATCH:
            op = code[pattern]
            pattern += 1
            if op == LITERAL:
                if ptr >= end or ord(text[ptr]) != code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == MARK:
                index = code[pattern]
                if index & 1:
                    state.lastindex = index // 2 + 1
                if index > state.lastmark:
                    # The marks between the last one set and this one are unset.
                    following = state.lastmark + 1
                    while following < index:
                        state.mark[following] = -1
                        following += 1
                    state.lastmark = index
                state.mark[index] = ptr
                pattern += 1
            elif op == IN:
                if ptr >= end or not _in_charset(code, pattern + 1, ord(text[ptr])):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern]
                ptr += 1
            elif op == SUCCESS:
                if ctx.toplevel and (
                    (state.match_all and ptr != state.end)
                    or (state.must_advance and ptr == state.start)
                ):
                    ret = False
                    mode = _EXIT
                    continue
                state.ptr = ptr
                ret = True
                mode = _EXIT
            elif op == NOT_LITERAL:
                if ptr >= end or ord(text[ptr]) == code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == AT:
                if not _at(state, ptr, code[pattern]):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
            elif op == CATEGORY:
                if ptr >= end or not _category(code[pattern], ord(text[ptr])):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == ANY:
                if ptr >= end or ord(text[ptr]) == 10:
                    ret = False
                    mode = _EXIT
                    continue
                ptr += 1
            elif op == ANY_ALL:
                if ptr >= end:
                    ret = False
                    mode = _EXIT
                    continue
                ptr += 1
            elif op == LITERAL_IGNORE:
                if ptr >= end or ascii_tolower(ord(text[ptr])) != code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == LITERAL_UNI_IGNORE:
                if ptr >= end or unicode_tolower(ord(text[ptr])) != code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == LITERAL_LOC_IGNORE:
                if ptr >= end or not _locale_ignored(code[pattern], ord(text[ptr])):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == NOT_LITERAL_IGNORE:
                if ptr >= end or ascii_tolower(ord(text[ptr])) == code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == NOT_LITERAL_UNI_IGNORE:
                if ptr >= end or unicode_tolower(ord(text[ptr])) == code[pattern]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == NOT_LITERAL_LOC_IGNORE:
                if ptr >= end or _locale_ignored(code[pattern], ord(text[ptr])):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += 1
                ptr += 1
            elif op == IN_IGNORE:
                if ptr >= end or not _in_charset(
                    code, pattern + 1, ascii_tolower(ord(text[ptr]))
                ):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern]
                ptr += 1
            elif op == IN_UNI_IGNORE:
                if ptr >= end or not _in_charset(
                    code, pattern + 1, unicode_tolower(ord(text[ptr]))
                ):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern]
                ptr += 1
            elif op == IN_LOC_IGNORE:
                if ptr >= end or not _in_charset_locale(code, pattern + 1, ord(text[ptr])):
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern]
                ptr += 1
            elif op == JUMP or op == INFO:
                pattern += code[pattern]
            elif op == BRANCH:
                ctx.lastmark = state.lastmark
                ctx.lastindex = state.lastindex
                if state.repeat is not None:
                    _mark_push(state, ctx.lastmark)
                mode = _JUMP_BRANCH
                ret = False
                # The first alternative is tried as the loop below goes on from a failure
                # with nothing to restore: `pattern` is at the first alternative's skip.
                ctx.count = -1
            elif op == REPEAT_ONE:
                # <REPEAT_ONE> <skip> <1=min> <2=max> item <SUCCESS> tail
                if code[pattern + 1] > end - ptr:
                    ret = False
                    mode = _EXIT
                    continue
                state.ptr = ptr
                count = _count(state, code, pattern + 3, code[pattern + 2])
                ctx.count = count
                ptr += count
                if count < code[pattern + 1]:
                    ret = False
                    mode = _EXIT
                    continue
                if (
                    code[pattern + code[pattern]] == SUCCESS
                    and ptr == state.end
                    and not (ctx.toplevel and state.must_advance and ptr == state.start)
                ):
                    state.ptr = ptr
                    ret = True
                    mode = _EXIT
                    continue
                ctx.lastmark = state.lastmark
                ctx.lastindex = state.lastindex
                if state.repeat is not None:
                    _mark_push(state, ctx.lastmark)
                if code[pattern + code[pattern]] == LITERAL:
                    ctx.literal = code[pattern + code[pattern] + 1]
                    mode = _JUMP_REPEAT_ONE_1
                else:
                    mode = _JUMP_REPEAT_ONE_2
                # The loop below starts at the current count, with nothing tried yet.
                ret = False
                ctx.jump_started = False
            elif op == MIN_REPEAT_ONE:
                # <MIN_REPEAT_ONE> <skip> <1=min> <2=max> item <SUCCESS> tail
                if code[pattern + 1] > end - ptr:
                    ret = False
                    mode = _EXIT
                    continue
                state.ptr = ptr
                if code[pattern + 1] == 0:
                    ctx.count = 0
                else:
                    count = _count(state, code, pattern + 3, code[pattern + 1])
                    if count < code[pattern + 1]:
                        ret = False
                        mode = _EXIT
                        continue
                    ctx.count = count
                    ptr += count
                if code[pattern + code[pattern]] == SUCCESS and not (
                    ctx.toplevel
                    and (
                        (state.match_all and ptr != state.end)
                        or (state.must_advance and ptr == state.start)
                    )
                ):
                    state.ptr = ptr
                    ret = True
                    mode = _EXIT
                    continue
                ctx.lastmark = state.lastmark
                ctx.lastindex = state.lastindex
                if state.repeat is not None:
                    _mark_push(state, ctx.lastmark)
                mode = _JUMP_MIN_REPEAT_ONE
                ret = False
                ctx.jump_started = False
            elif op == POSSESSIVE_REPEAT_ONE:
                # <POSSESSIVE_REPEAT_ONE> <skip> <1=min> <2=max> item <SUCCESS> tail
                if ptr + code[pattern + 1] > end:
                    ret = False
                    mode = _EXIT
                    continue
                state.ptr = ptr
                count = _count(state, code, pattern + 3, code[pattern + 2])
                ctx.count = count
                ptr += count
                if count < code[pattern + 1]:
                    ret = False
                    mode = _EXIT
                    continue
                pattern += code[pattern]
                if (
                    code[pattern] == SUCCESS
                    and ptr == state.end
                    and not (ctx.toplevel and state.must_advance and ptr == state.start)
                ):
                    state.ptr = ptr
                    ret = True
                    mode = _EXIT
                    continue
            elif op == REPEAT:
                # <REPEAT> <skip> <1=min> <2=max> <3=repeat_index> item <UNTIL> tail
                ctx.repeat = _Repeat(pattern, state.repeat)
                state.repeat = ctx.repeat
                state.ptr = ptr
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(ctx.toplevel, _JUMP_REPEAT)
                pattern = pattern + code[pattern]
                mode = _ENTRANCE
            elif op == MAX_UNTIL:
                repeat = state.repeat
                if repeat is None:
                    raise RuntimeError("internal error in regular expression engine")
                ctx.repeat = repeat
                state.ptr = ptr
                ctx.count = repeat.count + 1
                if ctx.count < code[repeat.pattern + 1]:
                    # Not yet the least number of items.
                    repeat.count = ctx.count
                    ctx.pattern = pattern
                    ctx.ptr = ptr
                    parents.append(ctx)
                    ctx = _Context(ctx.toplevel, _JUMP_MAX_UNTIL_1)
                    pattern = repeat.pattern + 3
                    mode = _ENTRANCE
                    continue
                if (
                    ctx.count < code[repeat.pattern + 2] or code[repeat.pattern + 2] == MAXREPEAT
                ) and state.ptr != repeat.last_ptr:
                    # Enough items, but another one is tried first.
                    repeat.count = ctx.count
                    ctx.lastmark = state.lastmark
                    ctx.lastindex = state.lastindex
                    _mark_push(state, ctx.lastmark)
                    state.data.append(repeat.last_ptr)
                    repeat.last_ptr = state.ptr
                    ctx.pattern = pattern
                    ctx.ptr = ptr
                    parents.append(ctx)
                    ctx = _Context(ctx.toplevel, _JUMP_MAX_UNTIL_2)
                    pattern = repeat.pattern + 3
                    mode = _ENTRANCE
                    continue
                # No more items: the tail must match.
                state.repeat = repeat.previous
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(ctx.toplevel, _JUMP_MAX_UNTIL_3)
                mode = _ENTRANCE
            elif op == MIN_UNTIL:
                repeat = state.repeat
                if repeat is None:
                    raise RuntimeError("internal error in regular expression engine")
                ctx.repeat = repeat
                state.ptr = ptr
                ctx.count = repeat.count + 1
                if ctx.count < code[repeat.pattern + 1]:
                    repeat.count = ctx.count
                    ctx.pattern = pattern
                    ctx.ptr = ptr
                    parents.append(ctx)
                    ctx = _Context(ctx.toplevel, _JUMP_MIN_UNTIL_1)
                    pattern = repeat.pattern + 3
                    mode = _ENTRANCE
                    continue
                # The tail is tried first.
                state.repeat = repeat.previous
                ctx.lastmark = state.lastmark
                ctx.lastindex = state.lastindex
                if state.repeat is not None:
                    _mark_push(state, ctx.lastmark)
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(ctx.toplevel, _JUMP_MIN_UNTIL_2)
                mode = _ENTRANCE
            elif op == POSSESSIVE_REPEAT:
                # <POSSESSIVE_REPEAT> <skip> <1=min> <2=max> pattern <SUCCESS> tail
                state.ptr = ptr
                ctx.repeat = _Repeat(-1, state.repeat)
                state.repeat = ctx.repeat
                ctx.count = 0
                if ctx.count < code[pattern + 1]:
                    ctx.pattern = pattern
                    ctx.ptr = ptr
                    parents.append(ctx)
                    ctx = _Context(False, _JUMP_POSS_REPEAT_1)
                    pattern = pattern + 3
                    mode = _ENTRANCE
                    continue
                ptr = -1
                mode = _JUMP_POSS_REPEAT_2
                ctx.jump_started = False
            elif op == ATOMIC_GROUP:
                # <ATOMIC_GROUP> <skip> pattern <SUCCESS> tail
                state.ptr = ptr
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(False, _JUMP_ATOMIC_GROUP)
                pattern = pattern + 1
                mode = _ENTRANCE
            elif op == GROUPREF:
                found = _group_equal(state, code[pattern], ptr, 0)
                if found < 0:
                    ret = False
                    mode = _EXIT
                    continue
                ptr = found
                pattern += 1
            elif op == GROUPREF_IGNORE:
                found = _group_equal(state, code[pattern], ptr, 1)
                if found < 0:
                    ret = False
                    mode = _EXIT
                    continue
                ptr = found
                pattern += 1
            elif op == GROUPREF_UNI_IGNORE:
                found = _group_equal(state, code[pattern], ptr, 2)
                if found < 0:
                    ret = False
                    mode = _EXIT
                    continue
                ptr = found
                pattern += 1
            elif op == GROUPREF_LOC_IGNORE:
                found = _group_equal(state, code[pattern], ptr, 3)
                if found < 0:
                    ret = False
                    mode = _EXIT
                    continue
                ptr = found
                pattern += 1
            elif op == GROUPREF_EXISTS:
                # <GROUPREF_EXISTS> <group> <skip> codeyes <JUMP> codeno ...
                groupref = code[pattern] * 2
                if groupref >= state.lastmark:
                    pattern += code[pattern + 1]
                    continue
                begin = state.mark[groupref]
                finish = state.mark[groupref + 1]
                if begin < 0 or finish < 0 or finish < begin:
                    pattern += code[pattern + 1]
                    continue
                pattern += 2
            elif op == ASSERT:
                # <ASSERT> <skip> <back> <pattern>
                if ptr < code[pattern + 1]:
                    ret = False
                    mode = _EXIT
                    continue
                state.ptr = ptr - code[pattern + 1]
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(False, _JUMP_ASSERT)
                pattern = pattern + 2
                mode = _ENTRANCE
            elif op == ASSERT_NOT:
                # <ASSERT_NOT> <skip> <back> <pattern>
                if ptr >= code[pattern + 1]:
                    state.ptr = ptr - code[pattern + 1]
                    ctx.lastmark = state.lastmark
                    ctx.lastindex = state.lastindex
                    if state.repeat is not None:
                        _mark_push(state, ctx.lastmark)
                    ctx.pattern = pattern
                    ctx.ptr = ptr
                    parents.append(ctx)
                    ctx = _Context(False, _JUMP_ASSERT_NOT)
                    pattern = pattern + 2
                    mode = _ENTRANCE
                    continue
                pattern += code[pattern]
            elif op == FAILURE:
                ret = False
                mode = _EXIT
            else:
                raise RuntimeError("internal error in regular expression engine")
            continue

        if mode == _EXIT:
            jump = ctx.jump
            if not parents:
                return ret
            ctx = parents.pop()
            pattern = ctx.pattern
            ptr = ctx.ptr
            mode = jump
            continue

        if mode == _JUMP_BRANCH:
            # <BRANCH> <0=skip> code <JUMP> ... <NULL>; `ret` is what the alternative at
            # `pattern` gave, unless none was tried yet.
            if ctx.count >= 0:
                if ret:
                    if state.repeat is not None:
                        _mark_discard(state, ctx.lastmark)
                    ret = True
                    mode = _EXIT
                    continue
                if state.repeat is not None:
                    _mark_pop(state, ctx.lastmark, False)
                state.lastmark = ctx.lastmark
                state.lastindex = ctx.lastindex
                pattern += code[pattern]
            ctx.count = 0
            while code[pattern]:
                if code[pattern + 1] == LITERAL and (
                    ptr >= end or ord(text[ptr]) != code[pattern + 2]
                ):
                    pattern += code[pattern]
                    continue
                if code[pattern + 1] == IN and (
                    ptr >= end or not _in_charset(code, pattern + 3, ord(text[ptr]))
                ):
                    pattern += code[pattern]
                    continue
                break
            if code[pattern]:
                state.ptr = ptr
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(ctx.toplevel, _JUMP_BRANCH)
                pattern = pattern + 1
                mode = _ENTRANCE
                continue
            if state.repeat is not None:
                _mark_discard(state, ctx.lastmark)
            ret = False
            mode = _EXIT
            continue

        if mode == _JUMP_REPEAT_ONE_1:
            # The tail starts with a literal: positions where it cannot match are skipped.
            if ctx.jump_started:
                if ret:
                    if state.repeat is not None:
                        _mark_discard(state, ctx.lastmark)
                    ret = True
                    mode = _EXIT
                    continue
                if state.repeat is not None:
                    _mark_pop(state, ctx.lastmark, False)
                state.lastmark = ctx.lastmark
                state.lastindex = ctx.lastindex
                ptr -= 1
                ctx.count -= 1
            ctx.jump_started = True
            least = code[pattern + 1]
            while ctx.count >= least and (ptr >= end or ord(text[ptr]) != ctx.literal):
                ptr -= 1
                ctx.count -= 1
            if ctx.count < least:
                if state.repeat is not None:
                    _mark_discard(state, ctx.lastmark)
                ret = False
                mode = _EXIT
                continue
            state.ptr = ptr
            ctx.pattern = pattern
            ctx.ptr = ptr
            parents.append(ctx)
            ctx = _Context(ctx.toplevel, _JUMP_REPEAT_ONE_1)
            pattern = pattern + code[pattern]
            mode = _ENTRANCE
            continue

        if mode == _JUMP_REPEAT_ONE_2:
            if ctx.jump_started:
                if ret:
                    if state.repeat is not None:
                        _mark_discard(state, ctx.lastmark)
                    ret = True
                    mode = _EXIT
                    continue
                if state.repeat is not None:
                    _mark_pop(state, ctx.lastmark, False)
                state.lastmark = ctx.lastmark
                state.lastindex = ctx.lastindex
                ptr -= 1
                ctx.count -= 1
            ctx.jump_started = True
            if ctx.count < code[pattern + 1]:
                if state.repeat is not None:
                    _mark_discard(state, ctx.lastmark)
                ret = False
                mode = _EXIT
                continue
            state.ptr = ptr
            ctx.pattern = pattern
            ctx.ptr = ptr
            parents.append(ctx)
            ctx = _Context(ctx.toplevel, _JUMP_REPEAT_ONE_2)
            pattern = pattern + code[pattern]
            mode = _ENTRANCE
            continue

        if mode == _JUMP_MIN_REPEAT_ONE:
            if ctx.jump_started:
                if ret:
                    if state.repeat is not None:
                        _mark_discard(state, ctx.lastmark)
                    ret = True
                    mode = _EXIT
                    continue
                if state.repeat is not None:
                    _mark_pop(state, ctx.lastmark, False)
                state.lastmark = ctx.lastmark
                state.lastindex = ctx.lastindex
                state.ptr = ptr
                if _count(state, code, pattern + 3, 1) == 0:
                    if state.repeat is not None:
                        _mark_discard(state, ctx.lastmark)
                    ret = False
                    mode = _EXIT
                    continue
                ptr += 1
                ctx.count += 1
            ctx.jump_started = True
            most = code[pattern + 2]
            if most != MAXREPEAT and ctx.count > most:
                if state.repeat is not None:
                    _mark_discard(state, ctx.lastmark)
                ret = False
                mode = _EXIT
                continue
            state.ptr = ptr
            ctx.pattern = pattern
            ctx.ptr = ptr
            parents.append(ctx)
            ctx = _Context(ctx.toplevel, _JUMP_MIN_REPEAT_ONE)
            pattern = pattern + code[pattern]
            mode = _ENTRANCE
            continue

        if mode == _JUMP_REPEAT:
            repeat = ctx.repeat
            if repeat is not None:
                state.repeat = repeat.previous
            mode = _EXIT
            continue

        if mode == _JUMP_MAX_UNTIL_1:
            repeat = ctx.repeat
            if ret:
                mode = _EXIT
                continue
            if repeat is not None:
                repeat.count = ctx.count - 1
            state.ptr = ptr
            mode = _EXIT
            continue

        if mode == _JUMP_MAX_UNTIL_2:
            repeat = ctx.repeat
            if repeat is None:
                raise RuntimeError("internal error in regular expression engine")
            repeat.last_ptr = state.data.pop()
            if ret:
                _mark_discard(state, ctx.lastmark)
                mode = _EXIT
                continue
            _mark_pop(state, ctx.lastmark, True)
            state.lastmark = ctx.lastmark
            state.lastindex = ctx.lastindex
            repeat.count = ctx.count - 1
            state.ptr = ptr
            # No more items: the tail must match.
            state.repeat = repeat.previous
            ctx.pattern = pattern
            ctx.ptr = ptr
            parents.append(ctx)
            ctx = _Context(ctx.toplevel, _JUMP_MAX_UNTIL_3)
            mode = _ENTRANCE
            continue

        if mode == _JUMP_MAX_UNTIL_3:
            state.repeat = ctx.repeat
            if ret:
                mode = _EXIT
                continue
            state.ptr = ptr
            mode = _EXIT
            continue

        if mode == _JUMP_MIN_UNTIL_1:
            repeat = ctx.repeat
            if ret:
                mode = _EXIT
                continue
            if repeat is not None:
                repeat.count = ctx.count - 1
            state.ptr = ptr
            mode = _EXIT
            continue

        if mode == _JUMP_MIN_UNTIL_2:
            repeat = ctx.repeat
            if repeat is None:
                raise RuntimeError("internal error in regular expression engine")
            repeat_of_tail = state.repeat
            state.repeat = repeat
            if ret:
                if repeat_of_tail is not None:
                    _mark_discard(state, ctx.lastmark)
                mode = _EXIT
                continue
            if repeat_of_tail is not None:
                _mark_pop(state, ctx.lastmark, True)
            state.lastmark = ctx.lastmark
            state.lastindex = ctx.lastindex
            state.ptr = ptr
            most = code[repeat.pattern + 2]
            if (ctx.count >= most and most != MAXREPEAT) or state.ptr == repeat.last_ptr:
                ret = False
                mode = _EXIT
                continue
            repeat.count = ctx.count
            state.data.append(repeat.last_ptr)
            repeat.last_ptr = state.ptr
            ctx.pattern = pattern
            ctx.ptr = ptr
            parents.append(ctx)
            ctx = _Context(ctx.toplevel, _JUMP_MIN_UNTIL_3)
            pattern = repeat.pattern + 3
            mode = _ENTRANCE
            continue

        if mode == _JUMP_MIN_UNTIL_3:
            repeat = ctx.repeat
            if repeat is None:
                raise RuntimeError("internal error in regular expression engine")
            repeat.last_ptr = state.data.pop()
            if ret:
                mode = _EXIT
                continue
            repeat.count = ctx.count - 1
            state.ptr = ptr
            ret = False
            mode = _EXIT
            continue

        if mode == _JUMP_POSS_REPEAT_1:
            repeat = ctx.repeat
            if repeat is None:
                raise RuntimeError("internal error in regular expression engine")
            if not ret:
                state.ptr = ptr
                state.repeat = repeat.previous
                mode = _EXIT
                continue
            ctx.count += 1
            if ctx.count < code[pattern + 1]:
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(False, _JUMP_POSS_REPEAT_1)
                pattern = pattern + 3
                mode = _ENTRANCE
                continue
            ptr = -1
            ctx.jump_started = False
            mode = _JUMP_POSS_REPEAT_2
            continue

        if mode == _JUMP_POSS_REPEAT_2:
            repeat = ctx.repeat
            if repeat is None:
                raise RuntimeError("internal error in regular expression engine")
            stop = False
            if ctx.jump_started:
                if ret:
                    _mark_discard(state, ctx.lastmark)
                    ctx.count += 1
                else:
                    _mark_pop(state, ctx.lastmark, True)
                    state.lastmark = ctx.lastmark
                    state.lastindex = ctx.lastindex
                    state.ptr = ptr
                    stop = True
            ctx.jump_started = True
            most = code[pattern + 2]
            if not stop and (ctx.count < most or most == MAXREPEAT) and state.ptr != ptr:
                ctx.lastmark = state.lastmark
                ctx.lastindex = state.lastindex
                _mark_push(state, ctx.lastmark)
                ptr = state.ptr
                ctx.pattern = pattern
                ctx.ptr = ptr
                parents.append(ctx)
                ctx = _Context(False, _JUMP_POSS_REPEAT_2)
                pattern = pattern + 3
                mode = _ENTRANCE
                continue
            state.repeat = repeat.previous
            pattern += code[pattern] + 1
            ptr = state.ptr
            mode = _DISPATCH
            continue

        if mode == _JUMP_ATOMIC_GROUP:
            if not ret:
                state.ptr = ptr
                mode = _EXIT
                continue
            pattern += code[pattern]
            ptr = state.ptr
            mode = _DISPATCH
            continue

        if mode == _JUMP_ASSERT:
            if not ret:
                mode = _EXIT
                continue
            pattern += code[pattern]
            mode = _DISPATCH
            continue

        if mode == _JUMP_ASSERT_NOT:
            if ret:
                if state.repeat is not None:
                    _mark_discard(state, ctx.lastmark)
                ret = False
                mode = _EXIT
                continue
            if state.repeat is not None:
                _mark_pop(state, ctx.lastmark, True)
            state.lastmark = ctx.lastmark
            state.lastindex = ctx.lastindex
            pattern += code[pattern]
            mode = _DISPATCH
            continue

        raise RuntimeError("internal error in regular expression engine")


def search(state: State, code: list[int]) -> bool:
    """Returns whether the code matches at some position from `state.start` on; on success
    `state.start` and `state.ptr` are the bounds of the match."""
    text = state.text
    ptr = state.start
    end = state.end
    if ptr > end:
        return False
    pattern = 0
    prefix_len = 0
    prefix_skip = 0
    prefix = 0
    charset = -1
    flags = 0
    if code[0] == INFO:
        # <INFO> <1=skip> <2=flags> <3=min> <4=max> <5=prefix info>
        flags = code[2]
        if code[3] != 0 and end - ptr < code[3]:
            return False
        if code[3] > 1:
            # The last positions where too few characters follow are not tried, but one
            # character is left for a search of a literal.
            end -= code[3] - 1
            if end <= ptr:
                end = ptr
        if flags & SRE_INFO_PREFIX:
            # <length> <skip> <prefix data> <overlap data>
            prefix_len = code[5]
            prefix_skip = code[6]
            prefix = 7
        elif flags & SRE_INFO_CHARSET:
            charset = 5
        pattern = 1 + code[1]

    if prefix_len == 1:
        # The pattern starts with a literal character.
        literal = code[prefix]
        end = state.end
        state.must_advance = False
        while ptr < end:
            while ord(text[ptr]) != literal:
                ptr += 1
                if ptr >= end:
                    return False
            state.start = ptr
            state.ptr = ptr + prefix_skip
            if flags & SRE_INFO_LITERAL:
                return True
            if _match(state, code, pattern + 2 * prefix_skip, False):
                return True
            ptr += 1
            state.lastmark = -1
            state.lastindex = -1
        return False

    if prefix_len > 1:
        # The pattern starts with a known prefix; the overlap table skips ahead.
        overlap = prefix + prefix_len - 1
        end = state.end
        if prefix_len > end - ptr:
            return False
        while ptr < end:
            first = code[prefix]
            while True:
                found = ord(text[ptr])
                ptr += 1
                if found == first:
                    break
                if ptr >= end:
                    return False
            if ptr >= end:
                return False
            index = 1
            state.must_advance = False
            while True:
                if ord(text[ptr]) == code[prefix + index]:
                    index += 1
                    if index != prefix_len:
                        ptr += 1
                        if ptr >= end:
                            return False
                        continue
                    # A possible match.
                    state.start = ptr - (prefix_len - 1)
                    state.ptr = ptr - (prefix_len - prefix_skip - 1)
                    if flags & SRE_INFO_LITERAL:
                        return True
                    if _match(state, code, pattern + 2 * prefix_skip, False):
                        return True
                    ptr += 1
                    if ptr >= end:
                        return False
                    state.lastmark = -1
                    state.lastindex = -1
                index = code[overlap + index]
                if index == 0:
                    break
        return False

    if charset >= 0:
        # The pattern starts with a character of a known set.
        end = state.end
        state.must_advance = False
        while True:
            while ptr < end and not _in_charset(code, charset, ord(text[ptr])):
                ptr += 1
            if ptr >= end:
                return False
            state.start = ptr
            state.ptr = ptr
            if _match(state, code, pattern, False):
                return True
            ptr += 1
            state.lastmark = -1
            state.lastindex = -1

    state.start = ptr
    state.ptr = ptr
    status = _match(state, code, pattern, True)
    state.must_advance = False
    if (
        not status
        and code[pattern] == AT
        and (code[pattern + 1] == AT_BEGINNING or code[pattern + 1] == AT_BEGINNING_STRING)
    ):
        state.start = end
        state.ptr = end
        return False
    while not status and ptr < end:
        ptr += 1
        state.lastmark = -1
        state.lastindex = -1
        state.start = ptr
        state.ptr = ptr
        status = _match(state, code, pattern, False)
    return status
