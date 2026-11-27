"""The compiler of parsed regular expressions into the code `_re_engine` runs (LIB-35).

It is CPython's `re._compiler` in typed Python: the same code words, the same INFO block
with its literal prefix or first-character set, and the same printout under `re.DEBUG`.
"""

from __future__ import annotations

from _re_casefix import EXTRA_CASES
from _re_constants import (
    ANY,
    ANY_ALL,
    ASSERT,
    ASSERT_NOT,
    AT,
    ATCODES,
    ATOMIC_GROUP,
    BIGCHARSET,
    BRANCH,
    CATEGORY,
    CHARSET,
    CHCODES,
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
    MAX_REPEAT,
    MAX_UNTIL,
    MAXREPEAT,
    MIN_REPEAT,
    MIN_REPEAT_ONE,
    MIN_UNTIL,
    NEGATE,
    NOT_LITERAL,
    NOT_LITERAL_IGNORE,
    NOT_LITERAL_LOC_IGNORE,
    NOT_LITERAL_UNI_IGNORE,
    OPCODES,
    POSSESSIVE_REPEAT,
    POSSESSIVE_REPEAT_ONE,
    RANGE,
    RANGE_UNI_IGNORE,
    REPEAT,
    REPEAT_ONE,
    SRE_FLAG_DEBUG,
    SRE_FLAG_DOTALL,
    SRE_FLAG_IGNORECASE,
    SRE_FLAG_LOCALE,
    SRE_FLAG_MULTILINE,
    SRE_FLAG_UNICODE,
    SRE_INFO_CHARSET,
    SRE_INFO_LITERAL,
    SRE_INFO_PREFIX,
    SUBPATTERN,
    SUCCESS,
    at_locale,
    at_multiline,
    at_unicode,
    category_locale,
    category_negated,
    category_unicode,
    error,
)
from _re_engine import ascii_iscased, ascii_tolower, unicode_iscased, unicode_tolower
from _re_parser import TYPE_FLAGS, Node, SubPattern, parse

__all__ = ["Compiled", "compile_pattern"]

MAXCODE = (1 << 32) - 1

# How a pattern that ignores case folds a character: not at all, as ASCII or as Unicode.
_FOLD_NONE = 0
_FOLD_ASCII = 1
_FOLD_UNICODE = 2


class Compiled:
    """What compiling a pattern gives: its code, its flags and its groups."""

    def __init__(
        self, code: list[int], flags: int, groups: int, groupindex: dict[str, int]
    ) -> None:
        self.code = code
        self.flags = flags
        self.groups = groups
        self.groupindex = groupindex
        indexgroup: list[str | None] = []
        for _ in range(groups + 1):
            indexgroup.append(None)
        for name, index in groupindex.items():
            indexgroup[index] = name
        self.indexgroup = indexgroup


def _combine_flags(flags: int, add_flags: int, del_flags: int) -> int:
    if add_flags & TYPE_FLAGS:
        flags &= ~TYPE_FLAGS
    return (flags | add_flags) & ~del_flags


def _fold_of(flags: int) -> int:
    if (flags & SRE_FLAG_IGNORECASE) != 0 and (flags & SRE_FLAG_LOCALE) == 0:
        if flags & SRE_FLAG_UNICODE:
            return _FOLD_UNICODE
        return _FOLD_ASCII
    return _FOLD_NONE


def _iscased(fold: int, character: int) -> bool:
    if fold == _FOLD_UNICODE:
        return unicode_iscased(character)
    return ascii_iscased(character)


def _tolower(fold: int, character: int) -> int:
    if fold == _FOLD_UNICODE:
        return unicode_tolower(character)
    return ascii_tolower(character)


def _ignoring(op: int, kind: int) -> int:
    """Returns the operator of LITERAL or NOT_LITERAL that ignores case as `kind` says:
    0 for ASCII, 1 for the locale, 2 for Unicode."""
    if op == LITERAL:
        if kind == 0:
            return LITERAL_IGNORE
        if kind == 1:
            return LITERAL_LOC_IGNORE
        return LITERAL_UNI_IGNORE
    if kind == 0:
        return NOT_LITERAL_IGNORE
    if kind == 1:
        return NOT_LITERAL_LOC_IGNORE
    return NOT_LITERAL_UNI_IGNORE


def _repeat_codes(op: int) -> tuple[int, int, int]:
    """Returns the operators a repeat compiles to: its general form, the end of its item,
    and its form for an item of one character."""
    if op == MIN_REPEAT:
        return (REPEAT, MIN_UNTIL, MIN_REPEAT_ONE)
    if op == MAX_REPEAT:
        return (REPEAT, MAX_UNTIL, REPEAT_ONE)
    return (POSSESSIVE_REPEAT, SUCCESS, POSSESSIVE_REPEAT_ONE)


def _compile(code: list[int], data: list[Node], flags: int) -> None:
    fold = _fold_of(flags)
    for node in data:
        op = node.op
        if op == LITERAL or op == NOT_LITERAL:
            character = node.code
            if not flags & SRE_FLAG_IGNORECASE:
                code.append(op)
                code.append(character)
            elif flags & SRE_FLAG_LOCALE:
                code.append(_ignoring(op, 1))
                code.append(character)
            elif not _iscased(fold, character):
                code.append(op)
                code.append(character)
            else:
                lower = _tolower(fold, character)
                if fold == _FOLD_ASCII:
                    code.append(_ignoring(op, 0))
                    code.append(lower)
                elif lower not in EXTRA_CASES:
                    code.append(_ignoring(op, 2))
                    code.append(lower)
                else:
                    code.append(IN_UNI_IGNORE)
                    skip = len(code)
                    code.append(0)
                    if op == NOT_LITERAL:
                        code.append(NEGATE)
                    code.append(LITERAL)
                    code.append(lower)
                    for other in EXTRA_CASES[lower]:
                        code.append(LITERAL)
                        code.append(other)
                    code.append(FAILURE)
                    code[skip] = len(code) - skip
        elif op == IN:
            charset, hascased = _optimize_charset(node.members, fold)
            if not charset:
                code.append(FAILURE)
            elif len(charset) == 1 and charset[0][0] == NEGATE:
                code.append(ANY_ALL)
            else:
                if flags & SRE_FLAG_IGNORECASE and flags & SRE_FLAG_LOCALE:
                    code.append(IN_LOC_IGNORE)
                elif not hascased:
                    code.append(IN)
                elif fold == _FOLD_ASCII:
                    code.append(IN_IGNORE)
                else:
                    code.append(IN_UNI_IGNORE)
                skip = len(code)
                code.append(0)
                _compile_charset(charset, flags, code)
                code[skip] = len(code) - skip
        elif op == ANY:
            code.append(ANY_ALL if flags & SRE_FLAG_DOTALL else ANY)
        elif op == MIN_REPEAT or op == MAX_REPEAT or op == POSSESSIVE_REPEAT:
            general, until, single = _repeat_codes(op)
            body = node.body
            if body is None:
                continue
            if _simple(body):
                code.append(single)
                skip = len(code)
                code.append(0)
                code.append(node.low)
                code.append(node.high)
                _compile(code, body.data, flags)
                code.append(SUCCESS)
                code[skip] = len(code) - skip
            else:
                code.append(general)
                skip = len(code)
                code.append(0)
                code.append(node.low)
                code.append(node.high)
                _compile(code, body.data, flags)
                code[skip] = len(code) - skip
                code.append(until)
        elif op == SUBPATTERN:
            group = node.code
            if group:
                code.append(MARK)
                code.append((group - 1) * 2)
            body = node.body
            if body is not None:
                _compile(code, body.data, _combine_flags(flags, node.low, node.high))
            if group:
                code.append(MARK)
                code.append((group - 1) * 2 + 1)
        elif op == ATOMIC_GROUP:
            code.append(ATOMIC_GROUP)
            skip = len(code)
            code.append(0)
            body = node.body
            if body is not None:
                _compile(code, body.data, flags)
            code.append(SUCCESS)
            code[skip] = len(code) - skip
        elif op == SUCCESS or op == FAILURE:
            code.append(op)
        elif op == ASSERT or op == ASSERT_NOT:
            code.append(op)
            skip = len(code)
            code.append(0)
            body = node.body
            if body is None:
                continue
            if node.code >= 0:
                code.append(0)
            else:
                low, high = body.getwidth()
                if low > MAXCODE:
                    raise error("looks too much behind")
                if low != high:
                    raise error("look-behind requires fixed-width pattern")
                code.append(low)
            _compile(code, body.data, flags)
            code.append(SUCCESS)
            code[skip] = len(code) - skip
        elif op == AT:
            position = node.code
            if flags & SRE_FLAG_MULTILINE:
                position = at_multiline(position)
            if flags & SRE_FLAG_LOCALE:
                position = at_locale(position)
            elif flags & SRE_FLAG_UNICODE:
                position = at_unicode(position)
            code.append(AT)
            code.append(position)
        elif op == BRANCH:
            code.append(BRANCH)
            tails: list[int] = []
            for branch in node.branches:
                skip = len(code)
                code.append(0)
                _compile(code, branch.data, flags)
                code.append(JUMP)
                tails.append(len(code))
                code.append(0)
                code[skip] = len(code) - skip
            code.append(FAILURE)
            for tail in tails:
                code[tail] = len(code) - tail
        elif op == GROUPREF:
            if not flags & SRE_FLAG_IGNORECASE:
                code.append(GROUPREF)
            elif flags & SRE_FLAG_LOCALE:
                code.append(GROUPREF_LOC_IGNORE)
            elif fold == _FOLD_ASCII:
                code.append(GROUPREF_IGNORE)
            else:
                code.append(GROUPREF_UNI_IGNORE)
            code.append(node.code - 1)
        elif op == GROUPREF_EXISTS:
            code.append(GROUPREF_EXISTS)
            code.append(node.code - 1)
            skipyes = len(code)
            code.append(0)
            body = node.body
            if body is not None:
                _compile(code, body.data, flags)
            orelse = node.orelse
            if orelse is not None and len(orelse.data) > 0:
                code.append(JUMP)
                skipno = len(code)
                code.append(0)
                code[skipyes] = len(code) - skipyes + 1
                _compile(code, orelse.data, flags)
                code[skipno] = len(code) - skipno
            else:
                code[skipyes] = len(code) - skipyes + 1
        else:
            raise error(f"internal: unsupported operand type {OPCODES[op]}")


def _compile_charset(charset: list[tuple[int, list[int]]], flags: int, code: list[int]) -> None:
    for op, values in charset:
        code.append(op)
        if op == CATEGORY:
            category = values[0]
            if flags & SRE_FLAG_LOCALE:
                category = category_locale(category)
            elif flags & SRE_FLAG_UNICODE:
                category = category_unicode(category)
            code.append(category)
        else:
            code.extend(values)
    code.append(FAILURE)


def _as_items(members: list[tuple[int, int, int]]) -> list[tuple[int, list[int]]]:
    """Returns the members of a set as the operators and values its code holds."""
    items: list[tuple[int, list[int]]] = []
    for op, first, second in members:
        if op == RANGE or op == RANGE_UNI_IGNORE:
            items.append((op, [first, second]))
        elif op == NEGATE:
            items.append((op, []))
        else:
            items.append((op, [first]))
    return items


def _mark(charmap: bytearray, index: int) -> bool:
    """Sets the bit of `index`; returns False when the map is too short to hold it."""
    if index >= len(charmap):
        return False
    charmap[index] = 1
    return True


def _optimize_charset(
    members: list[tuple[int, int, int]], fold: int
) -> tuple[list[tuple[int, list[int]]], bool]:
    """Returns the members of a set in their shortest code, and whether case matters."""
    out: list[tuple[int, list[int]]] = []
    tail: list[tuple[int, int, int]] = []
    charmap = bytearray(256)
    hascased = False
    for member in members:
        op, first, second = member
        while True:
            fits = True
            if op == LITERAL:
                if fold != _FOLD_NONE:
                    first = _tolower(fold, first)
                    fits = _mark(charmap, first)
                    if fits and fold == _FOLD_UNICODE and first in EXTRA_CASES:
                        for other in EXTRA_CASES[first]:
                            fits = fits and _mark(charmap, other)
                    if fits and not hascased and _iscased(fold, first):
                        hascased = True
                else:
                    fits = _mark(charmap, first)
            elif op == RANGE:
                if fold != _FOLD_NONE:
                    for character in range(first, second + 1):
                        lower = _tolower(fold, character)
                        if not _mark(charmap, lower):
                            fits = False
                            break
                        if fold == _FOLD_UNICODE and lower in EXTRA_CASES:
                            for other in EXTRA_CASES[lower]:
                                if not _mark(charmap, other):
                                    fits = False
                                    break
                            if not fits:
                                break
                    if fits and not hascased:
                        for character in range(first, second + 1):
                            if _iscased(fold, character):
                                hascased = True
                                break
                else:
                    for character in range(first, second + 1):
                        if not _mark(charmap, character):
                            fits = False
                            break
            elif op == NEGATE:
                out.append((op, []))
            elif op == CATEGORY and (CATEGORY, category_negated(first), 0) in tail:
                # A set such as [\s\S] holds every character.
                if out:
                    return ([], False)
                return ([(NEGATE, [])], False)
            else:
                tail.append(member)
            if fits:
                break
            if len(charmap) == 256:
                # The set holds characters past latin-1: the map grows to the BMP.
                charmap.extend(bytearray(0xFF00))
                continue
            # The set holds characters past the BMP; those of a range in the BMP are set.
            if fold != _FOLD_NONE:
                if op == RANGE:
                    if fold == _FOLD_UNICODE:
                        op = RANGE_UNI_IGNORE
                    hascased = True
                elif not hascased and _iscased(fold, first):
                    hascased = True
            tail.append((op, first, second))
            break

    runs: list[tuple[int, int]] = []
    compressible = True
    start = 0
    while True:
        found = charmap.find(1, start)
        if found < 0:
            break
        if len(runs) >= 2:
            compressible = False
            break
        start = charmap.find(0, found)
        if start < 0:
            runs.append((found, len(charmap)))
            break
        runs.append((found, start))
    if compressible:
        for low, high in runs:
            if high - low == 1:
                out.append((LITERAL, [low]))
            else:
                out.append((RANGE, [low, high - 1]))
        out.extend(_as_items(tail))
        if hascased or len(out) < len(members):
            return (out, hascased)
        return (_as_items(members), hascased)

    if len(charmap) == 256:
        out.append((CHARSET, _mk_bitmap(charmap)))
        out.extend(_as_items(tail))
        return (out, hascased)

    # A big set: its map is cut into chunks of 256 characters, each chunk kept once, and
    # a table of 256 block numbers says which chunk each part of the BMP takes.
    blocks: dict[bytes, int] = {}
    mapping = bytearray(256)
    count = 0
    data = bytearray()
    for index in range(0, 65536, 256):
        chunk = bytes(charmap[index : index + 256])
        known = blocks.get(chunk)
        if known is not None:
            mapping[index // 256] = known
        else:
            blocks[chunk] = count
            mapping[index // 256] = count
            count += 1
            data.extend(chunk)
    words = [count]
    words.extend(_bytes_to_codes(mapping))
    words.extend(_mk_bitmap(data))
    out.append((BIGCHARSET, words))
    out.extend(_as_items(tail))
    return (out, hascased)


def _mk_bitmap(bits: bytearray) -> list[int]:
    """Returns the bits of a map, 32 to a word, the first lowest."""
    words: list[int] = []
    for base in range(0, len(bits), 32):
        word = 0
        for offset in range(32):
            if bits[base + offset]:
                word |= 1 << offset
        words.append(word)
    return words


def _bytes_to_codes(table: bytearray) -> list[int]:
    """Returns bytes packed four to a word, the first lowest."""
    words: list[int] = []
    for base in range(0, len(table), 4):
        words.append(
            table[base]
            | (table[base + 1] << 8)
            | (table[base + 2] << 16)
            | (table[base + 3] << 24)
        )
    return words


def _simple(pattern: SubPattern) -> bool:
    """Returns whether a pattern is one item of one character."""
    if len(pattern.data) != 1:
        return False
    node = pattern.data[0]
    if node.op == SUBPATTERN:
        body = node.body
        return node.code == 0 and body is not None and _simple(body)
    return node.op in (LITERAL, NOT_LITERAL, ANY, IN)


def _generate_overlap_table(prefix: list[int]) -> list[int]:
    """Returns for each index of the prefix how much of the prefix ends there."""
    table = [0] * len(prefix)
    for index in range(1, len(prefix)):
        overlap = table[index - 1]
        while prefix[index] != prefix[overlap]:
            if overlap == 0:
                table[index] = 0
                break
            overlap = table[overlap - 1]
        else:
            table[index] = overlap + 1
    return table


def _get_iscased(flags: int) -> int:
    if not flags & SRE_FLAG_IGNORECASE:
        return _FOLD_NONE
    if flags & SRE_FLAG_UNICODE:
        return _FOLD_UNICODE
    return _FOLD_ASCII


def _get_literal_prefix(pattern: SubPattern, flags: int) -> tuple[list[int], int, bool]:
    """Returns the literal characters the pattern starts with, where the match starts in
    them (-1 for no group) and whether they are the whole pattern."""
    prefix: list[int] = []
    prefix_skip = -1
    cased = _get_iscased(flags)
    for node in pattern.data:
        if node.op == LITERAL:
            if cased != _FOLD_NONE and _iscased(cased, node.code):
                return (prefix, prefix_skip, False)
            prefix.append(node.code)
        elif node.op == SUBPATTERN:
            inner = _combine_flags(flags, node.low, node.high)
            if inner & SRE_FLAG_IGNORECASE and inner & SRE_FLAG_LOCALE:
                return (prefix, prefix_skip, False)
            body = node.body
            if body is None:
                return (prefix, prefix_skip, False)
            inner_prefix, inner_skip, got_all = _get_literal_prefix(body, inner)
            if prefix_skip < 0:
                if node.code:
                    prefix_skip = len(prefix)
                elif inner_skip >= 0:
                    prefix_skip = len(prefix) + inner_skip
            prefix.extend(inner_prefix)
            if not got_all:
                return (prefix, prefix_skip, False)
        else:
            return (prefix, prefix_skip, False)
    return (prefix, prefix_skip, True)


def _get_charset_prefix(pattern: SubPattern, flags: int) -> list[tuple[int, int, int]] | None:
    """Returns the set the first character of every match is in, when there is one."""
    current = pattern
    while True:
        if not current.data:
            return None
        node = current.data[0]
        if node.op != SUBPATTERN:
            break
        body = node.body
        if body is None:
            return None
        flags = _combine_flags(flags, node.low, node.high)
        if flags & SRE_FLAG_IGNORECASE and flags & SRE_FLAG_LOCALE:
            return None
        current = body
    cased = _get_iscased(flags)
    if node.op == LITERAL:
        if cased != _FOLD_NONE and _iscased(cased, node.code):
            return None
        return [(LITERAL, node.code, 0)]
    if node.op == BRANCH:
        charset: list[tuple[int, int, int]] = []
        for branch in node.branches:
            if not branch.data:
                return None
            first = branch.data[0]
            if first.op == LITERAL and not (
                cased != _FOLD_NONE and _iscased(cased, first.code)
            ):
                charset.append((LITERAL, first.code, 0))
            else:
                return None
        return charset
    if node.op == IN:
        if cased != _FOLD_NONE:
            for op, low, high in node.members:
                if op == LITERAL:
                    if _iscased(cased, low):
                        return None
                elif op == RANGE:
                    if high > 0xFFFF:
                        return None
                    for character in range(low, high + 1):
                        if _iscased(cased, character):
                            return None
        return node.members
    return None


def _compile_info(code: list[int], pattern: SubPattern, flags: int) -> None:
    """Writes the INFO block: the bounds of a match's length and a literal prefix or the
    set of first characters a search looks for."""
    low, high = pattern.getwidth()
    if high > MAXCODE:
        high = MAXCODE
    if low == 0:
        code.extend([INFO, 4, 0, low, high])
        return
    prefix: list[int] = []
    prefix_skip = -1
    got_all = False
    charset: list[tuple[int, list[int]]] = []
    if not (flags & SRE_FLAG_IGNORECASE and flags & SRE_FLAG_LOCALE):
        prefix, prefix_skip, got_all = _get_literal_prefix(pattern, flags)
        if not prefix:
            members = _get_charset_prefix(pattern, flags)
            if members:
                charset = _optimize_charset(members, _FOLD_NONE)[0]
                if len(charset) == 1 and charset[0][0] == NEGATE:
                    charset = []
    code.append(INFO)
    skip = len(code)
    code.append(0)
    mask = 0
    if prefix:
        mask = SRE_INFO_PREFIX
        if prefix_skip < 0 and got_all:
            mask |= SRE_INFO_LITERAL
    elif charset:
        mask |= SRE_INFO_CHARSET
    code.append(mask)
    if low < MAXCODE:
        code.append(low)
    else:
        code.append(MAXCODE)
        prefix = prefix[:MAXCODE]
    code.append(high)
    if prefix:
        code.append(len(prefix))
        if prefix_skip < 0:
            prefix_skip = len(prefix)
        code.append(prefix_skip)
        code.extend(prefix)
        code.extend(_generate_overlap_table(prefix))
    elif charset:
        _compile_charset(charset, flags, code)
    code[skip] = len(code) - skip


def compile_pattern(text: str, original: str | bytes, istext: bool, flags: int) -> Compiled:
    """Parses and compiles a pattern, given as `text`, decoded from `original` when that is
    bytes."""
    parsed = parse(text, original, istext, flags)
    flags = parsed.state.flags | flags
    code: list[int] = []
    _compile_info(code, parsed, flags)
    _compile(code, parsed.data, flags)
    code.append(SUCCESS)
    if flags & SRE_FLAG_DEBUG:
        print()
        _Disassembler(code).run()
    return Compiled(code, flags, parsed.state.groups - 1, parsed.state.groupdict)


def _hex_code(words: list[int]) -> str:
    return "[" + ", ".join(f"{word:#010x}" for word in words) + "]"


class _Disassembler:
    """Prints compiled code as `re.DEBUG` does."""

    def __init__(self, code: list[int]) -> None:
        self.code = code
        self.labels: set[int] = set()
        self.level = 0
        self.width = len(str(len(code) - 1))

    def line(self, start: int, parts: list[str], to: int | None = None) -> None:
        if to is not None:
            self.labels.add(to)
            parts.append(f"(to {to})")
        marker = ":" if start in self.labels else "."
        print(str(start).rjust(self.width) + marker + " " + "  " * (self.level - 1), end="")
        print(" ".join(parts))

    def line2(self, parts: list[str]) -> None:
        print(" " * (self.width + 2 * self.level), end="")
        print(" ".join(parts))

    def run(self) -> None:
        self.walk(0, len(self.code))

    def walk(self, start: int, end: int) -> None:
        code = self.code
        self.level += 1
        index = start
        while index < end:
            start = index
            op = code[index]
            index += 1
            name = OPCODES[op]
            if op in (SUCCESS, FAILURE, ANY, ANY_ALL, MAX_UNTIL, MIN_UNTIL, NEGATE):
                self.line(start, [name])
            elif op in (
                LITERAL,
                NOT_LITERAL,
                LITERAL_IGNORE,
                NOT_LITERAL_IGNORE,
                LITERAL_UNI_IGNORE,
                NOT_LITERAL_UNI_IGNORE,
                LITERAL_LOC_IGNORE,
                NOT_LITERAL_LOC_IGNORE,
            ):
                argument = code[index]
                index += 1
                self.line(start, [name, f"{argument:#02x} ({chr(argument)!r})"])
            elif op == AT:
                argument = code[index]
                index += 1
                self.line(start, [name, ATCODES[argument][3:]])
            elif op == CATEGORY:
                argument = code[index]
                index += 1
                self.line(start, [name, CHCODES[argument][9:]])
            elif op in (IN, IN_IGNORE, IN_UNI_IGNORE, IN_LOC_IGNORE):
                skip = code[index]
                self.line(start, [name, str(skip)], index + skip)
                self.walk(index + 1, index + skip)
                index += skip
            elif op == RANGE or op == RANGE_UNI_IGNORE:
                low = code[index]
                high = code[index + 1]
                index += 2
                self.line(
                    start,
                    [name, f"{low:#02x} {high:#02x} ({chr(low)!r}-{chr(high)!r})"],
                )
            elif op == CHARSET:
                self.line(start, [name, _hex_code(code[index : index + 8])])
                index += 8
            elif op == BIGCHARSET:
                count = code[index]
                index += 1
                mapping: list[int] = []
                for word in code[index : index + 64]:
                    for shift in (0, 8, 16, 24):
                        mapping.append((word >> shift) & 0xFF)
                self.line(start, [name, str(count), str(mapping)])
                index += 64
                self.level += 1
                for _ in range(count):
                    self.line2([_hex_code(code[index : index + 8])])
                    index += 8
                self.level -= 1
            elif op in (MARK, GROUPREF, GROUPREF_IGNORE, GROUPREF_UNI_IGNORE, GROUPREF_LOC_IGNORE):
                argument = code[index]
                index += 1
                self.line(start, [name, str(argument)])
            elif op == JUMP:
                skip = code[index]
                self.line(start, [name, str(skip)], index + skip)
                index += 1
            elif op == BRANCH:
                skip = code[index]
                self.line(start, [name, str(skip)], index + skip)
                while skip:
                    self.walk(index + 1, index + skip)
                    index += skip
                    start = index
                    skip = code[index]
                    if skip:
                        self.line(start, ["branch", str(skip)], index + skip)
                    else:
                        self.line(start, ["FAILURE"])
                index += 1
            elif op in (REPEAT, REPEAT_ONE, MIN_REPEAT_ONE, POSSESSIVE_REPEAT, POSSESSIVE_REPEAT_ONE):
                skip = code[index]
                least = code[index + 1]
                most = code[index + 2]
                shown = "MAXREPEAT" if most == MAXREPEAT else str(most)
                self.line(start, [name, str(skip), str(least), shown], index + skip)
                self.walk(index + 3, index + skip)
                index += skip
            elif op == GROUPREF_EXISTS:
                argument = code[index]
                skip = code[index + 1]
                self.line(start, [name, str(argument), str(skip)], index + skip)
                index += 2
            elif op == ASSERT or op == ASSERT_NOT:
                skip = code[index]
                argument = code[index + 1]
                self.line(start, [name, str(skip), str(argument)], index + skip)
                self.walk(index + 2, index + skip)
                index += skip
            elif op == ATOMIC_GROUP:
                skip = code[index]
                self.line(start, [name, str(skip)], index + skip)
                self.walk(index + 1, index + skip)
                index += skip
            elif op == INFO:
                skip = code[index]
                flags = code[index + 1]
                least = code[index + 2]
                most = code[index + 3]
                shown = "MAXREPEAT" if most == MAXREPEAT else str(most)
                self.line(start, [name, str(skip), bin(flags), str(least), shown], index + skip)
                begin = index + 4
                if flags & SRE_INFO_PREFIX:
                    prefix_len = code[index + 4]
                    prefix_skip = code[index + 5]
                    self.line2(["  prefix_skip", str(prefix_skip)])
                    begin = index + 6
                    prefix = code[begin : begin + prefix_len]
                    shown_prefix = "[" + ", ".join(f"{word:#02x}" for word in prefix) + "]"
                    text = "".join(chr(word) for word in prefix)
                    self.line2(["  prefix", shown_prefix, f"({text!r})"])
                    begin += prefix_len
                    self.line2(["  overlap", str(code[begin : begin + prefix_len])])
                    begin += prefix_len
                if flags & SRE_INFO_CHARSET:
                    self.level += 1
                    self.line2(["in"])
                    self.walk(begin, index + skip)
                    self.level -= 1
                index += skip
            else:
                raise ValueError(name)
        self.level -= 1
