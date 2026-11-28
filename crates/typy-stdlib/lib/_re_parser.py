"""The parser of regular expressions and of the templates `re.sub` takes (LIB-35).

It is CPython's `re._parser` in typed Python: a pattern becomes a `SubPattern`, a list of
`Node`s, with the messages and positions of CPython's errors. A pattern of `bytes` is read
decoded as latin-1, as CPython's parser reads it.
"""

from __future__ import annotations

from _re_constants import (
    ANY,
    ASSERT,
    ASSERT_NOT,
    AT,
    AT_BEGINNING,
    AT_BEGINNING_STRING,
    AT_BOUNDARY,
    AT_END,
    AT_END_STRING,
    AT_NON_BOUNDARY,
    ATCODES,
    ATOMIC_GROUP,
    BRANCH,
    CATEGORY,
    CATEGORY_DIGIT,
    CATEGORY_NOT_DIGIT,
    CATEGORY_NOT_SPACE,
    CATEGORY_NOT_WORD,
    CATEGORY_SPACE,
    CATEGORY_WORD,
    CHCODES,
    FAILURE,
    GROUPREF,
    GROUPREF_EXISTS,
    IN,
    LITERAL,
    MAX_REPEAT,
    MAXGROUPS,
    MAXREPEAT,
    MIN_REPEAT,
    NEGATE,
    NOT_LITERAL,
    OPCODES,
    POSSESSIVE_REPEAT,
    RANGE,
    SRE_FLAG_ASCII,
    SRE_FLAG_DEBUG,
    SRE_FLAG_IGNORECASE,
    SRE_FLAG_LOCALE,
    SRE_FLAG_MULTILINE,
    SRE_FLAG_UNICODE,
    SRE_FLAG_VERBOSE,
    SRE_FLAG_DOTALL,
    SUBPATTERN,
    SUCCESS,
    PatternError,
    error,
)

__all__ = [
    "GLOBAL_FLAGS",
    "MAXWIDTH",
    "Node",
    "State",
    "SubPattern",
    "TYPE_FLAGS",
    "parse",
    "parse_template",
]

TYPE_FLAGS = SRE_FLAG_ASCII | SRE_FLAG_LOCALE | SRE_FLAG_UNICODE
GLOBAL_FLAGS = SRE_FLAG_DEBUG

# The largest width `SubPattern.getwidth` gives, beyond MAXREPEAT and any code word.
MAXWIDTH = 1 << 64

_SPECIAL_CHARS = ".\\[{()*+?^$|"
_REPEAT_CHARS = "*+?{"
_WHITESPACE = " \t\n\r\v\f"


def _flag(char: str) -> int:
    """Returns the flag an inline letter names, or 0 for another letter."""
    if char == "i":
        return SRE_FLAG_IGNORECASE
    if char == "L":
        return SRE_FLAG_LOCALE
    if char == "m":
        return SRE_FLAG_MULTILINE
    if char == "s":
        return SRE_FLAG_DOTALL
    if char == "x":
        return SRE_FLAG_VERBOSE
    if char == "a":
        return SRE_FLAG_ASCII
    if char == "u":
        return SRE_FLAG_UNICODE
    return 0


def _is_digit(char: str | None) -> bool:
    return char is not None and len(char) == 1 and "0" <= char <= "9"


def _is_octal(char: str | None) -> bool:
    return char is not None and len(char) == 1 and "0" <= char <= "7"


def _is_hex(char: str | None) -> bool:
    return char is not None and len(char) == 1 and char in "0123456789abcdefABCDEF"


def _is_ascii_letter(char: str) -> bool:
    return len(char) == 1 and ("a" <= char <= "z" or "A" <= char <= "Z")


class State:
    """What the parse of one pattern keeps: its flags, its groups and their widths."""

    def __init__(self) -> None:
        self.flags = 0
        self.groupdict: dict[str, int] = {}
        self.groupwidths: list[tuple[int, int] | None] = [None]
        self.lookbehindgroups: int | None = None
        self.grouprefpos: dict[int, int] = {}

    @property
    def groups(self) -> int:
        return len(self.groupwidths)

    def opengroup(self, name: str | None = None) -> int:
        group = self.groups
        self.groupwidths.append(None)
        if self.groups > MAXGROUPS:
            raise error("too many groups")
        if name is not None:
            other = self.groupdict.get(name)
            if other is not None:
                raise error(
                    f"redefinition of group name {name!r} as group {group}; was group {other}"
                )
            self.groupdict[name] = group
        return group

    def closegroup(self, group: int, pattern: SubPattern) -> None:
        self.groupwidths[group] = pattern.getwidth()

    def checkgroup(self, group: int) -> bool:
        return group < self.groups and self.groupwidths[group] is not None

    def checklookbehindgroup(self, group: int, source: Tokenizer) -> None:
        lookbehind = self.lookbehindgroups
        if lookbehind is not None:
            if not self.checkgroup(group):
                raise source.error("cannot refer to an open group")
            if group >= lookbehind:
                raise source.error("cannot refer to group defined in the same lookbehind subpattern")


class Node:
    """One element of a parsed pattern: an operator and what it takes.

    `code` is the character of LITERAL and NOT_LITERAL, the position of AT, the group of
    GROUPREF, SUBPATTERN (0 for none) and GROUPREF_EXISTS, and the direction of ASSERT and
    ASSERT_NOT; `low` and `high` are the bounds of a repeat and the flags SUBPATTERN turns
    on and off; `members` are those of IN, `branches` those of BRANCH, `body` the pattern
    a repeat, a group or an assertion holds and the yes-branch of GROUPREF_EXISTS, and
    `orelse` its no-branch.
    """

    def __init__(self, op: int, code: int = 0) -> None:
        self.op = op
        self.code = code
        self.low = 0
        self.high = 0
        # A member of a set is its operator and one or two values: LITERAL with its
        # character, RANGE with its bounds, CATEGORY with its category, NEGATE with none.
        self.members: list[tuple[int, int, int]] = []
        self.branches: list[SubPattern] = []
        self.body: SubPattern | None = None
        self.orelse: SubPattern | None = None

    def same(self, other: Node) -> bool:
        """Returns whether two nodes are alike, as CPython compares their tuples: one that
        holds a pattern is like none other."""
        if self.op != other.op:
            return False
        if self.op in (LITERAL, NOT_LITERAL, AT, GROUPREF):
            return self.code == other.code
        if self.op == IN:
            return self.members == other.members
        return self.op in (ANY, FAILURE)


def _set_node(members: list[tuple[int, int, int]]) -> Node:
    node = Node(IN)
    node.members = members
    return node


def _repeat_node(op: int, low: int, high: int, body: SubPattern) -> Node:
    node = Node(op)
    node.low = low
    node.high = high
    node.body = body
    return node


def _group_node(group: int, add_flags: int, del_flags: int, body: SubPattern) -> Node:
    node = Node(SUBPATTERN, group)
    node.low = add_flags
    node.high = del_flags
    node.body = body
    return node


def _code_name(code: int, names: list[str]) -> str:
    return names[code]


class SubPattern:
    """A parsed pattern or part of one: its nodes, in order."""

    def __init__(self, state: State, data: list[Node] | None = None) -> None:
        self.state = state
        self.data: list[Node] = []
        if data is not None:
            self.data = data
        self.width: tuple[int, int] | None = None

    def __len__(self) -> int:
        return len(self.data)

    def __bool__(self) -> bool:
        return len(self.data) > 0

    def dump(self, level: int = 0) -> None:
        """Prints the nodes as `re.DEBUG` does."""
        indent = "  " * level
        for node in self.data:
            op = node.op
            name = OPCODES[op]
            if op == IN:
                print(indent + name)
                for member in node.members:
                    print(indent + "  " + OPCODES[member[0]], _member_value(member))
            elif op == BRANCH:
                print(indent + name)
                first = True
                for branch in node.branches:
                    if not first:
                        print(indent + "OR")
                    first = False
                    branch.dump(level + 1)
            elif op == GROUPREF_EXISTS:
                print(indent + name, node.code)
                body = node.body
                if body is not None:
                    body.dump(level + 1)
                orelse = node.orelse
                if orelse is not None and len(orelse.data) > 0:
                    print(indent + "ELSE")
                    orelse.dump(level + 1)
            elif op == ATOMIC_GROUP:
                print(indent + name)
                body = node.body
                if body is not None:
                    body.dump(level + 1)
            elif op in (MAX_REPEAT, MIN_REPEAT, POSSESSIVE_REPEAT):
                high = "MAXREPEAT" if node.high == MAXREPEAT else str(node.high)
                print(indent + name + " " + str(node.low) + " " + high)
                body = node.body
                if body is not None:
                    body.dump(level + 1)
            elif op == SUBPATTERN:
                group = str(node.code) if node.code else "None"
                print(indent + name + " " + group + " " + str(node.low) + " " + str(node.high))
                body = node.body
                if body is not None:
                    body.dump(level + 1)
            elif op in (ASSERT, ASSERT_NOT):
                print(indent + name + " " + str(node.code))
                body = node.body
                if body is not None:
                    body.dump(level + 1)
            elif op == FAILURE:
                print(indent + name)
            elif op == AT:
                print(indent + name, ATCODES[node.code])
            elif op == ANY:
                print(indent + name, None)
            else:
                print(indent + name, node.code)

    def getwidth(self) -> tuple[int, int]:
        """Returns the least and the most characters the pattern matches."""
        width = self.width
        if width is not None:
            return width
        low = 0
        high = 0
        for node in self.data:
            op = node.op
            if op == BRANCH:
                least = MAXWIDTH
                most = 0
                for branch in node.branches:
                    branch_low, branch_high = branch.getwidth()
                    least = min(least, branch_low)
                    most = max(most, branch_high)
                low += least
                high += most
            elif op == ATOMIC_GROUP or op == SUBPATTERN:
                body = node.body
                if body is not None:
                    body_low, body_high = body.getwidth()
                    low += body_low
                    high += body_high
            elif op in (MAX_REPEAT, MIN_REPEAT, POSSESSIVE_REPEAT):
                body = node.body
                if body is not None:
                    body_low, body_high = body.getwidth()
                    low += body_low * node.low
                    if node.high == MAXREPEAT and body_high != 0:
                        high = MAXWIDTH
                    else:
                        high += body_high * node.high
            elif op in (ANY, RANGE, IN, LITERAL, NOT_LITERAL, CATEGORY):
                low += 1
                high += 1
            elif op == GROUPREF:
                known = self.state.groupwidths[node.code]
                if known is not None:
                    low += known[0]
                    high += known[1]
            elif op == GROUPREF_EXISTS:
                least = 0
                most = 0
                body = node.body
                if body is not None:
                    least, most = body.getwidth()
                orelse = node.orelse
                if orelse is not None:
                    other_low, other_high = orelse.getwidth()
                    least = min(least, other_low)
                    most = max(most, other_high)
                else:
                    least = 0
                low += least
                high += most
            elif op == SUCCESS:
                break
        found = (min(low, MAXWIDTH), min(high, MAXWIDTH))
        self.width = found
        return found


def _member_value(member: tuple[int, int, int]) -> str:
    op = member[0]
    if op == RANGE:
        return f"({member[1]}, {member[2]})"
    if op == CATEGORY:
        return _code_name(member[1], CHCODES)
    if op == NEGATE:
        return "None"
    return str(member[1])


class Tokenizer:
    """The characters of a pattern, a backslash escape read as one token of two."""

    def __init__(self, string: str, original: str | bytes, istext: bool) -> None:
        self.istext = istext
        self.string = original
        self.decoded_string = string
        self.index = 0
        self.next: str | None = None
        self._advance()

    def _advance(self) -> None:
        index = self.index
        text = self.decoded_string
        if index >= len(text):
            self.next = None
            return
        char = text[index]
        if char == "\\":
            index += 1
            if index >= len(text):
                raise error("bad escape (end of pattern)", self.string, len(text) - 1)
            char += text[index]
        self.index = index + 1
        self.next = char

    def match(self, char: str) -> bool:
        if char == self.next:
            self._advance()
            return True
        return False

    def get(self) -> str | None:
        this = self.next
        self._advance()
        return this

    def getwhile_hex(self, count: int) -> str:
        result = ""
        for _ in range(count):
            char = self.next
            if char is None or not _is_hex(char):
                break
            result += char
            self._advance()
        return result

    def getwhile_octal(self, count: int) -> str:
        result = ""
        for _ in range(count):
            char = self.next
            if char is None or not _is_octal(char):
                break
            result += char
            self._advance()
        return result

    def getuntil(self, terminator: str, name: str) -> str:
        result = ""
        while True:
            char = self.next
            self._advance()
            if char is None:
                if not result:
                    raise self.error("missing " + name)
                raise self.error(f"missing {terminator}, unterminated name", len(result))
            if char == terminator:
                if not result:
                    raise self.error("missing " + name, 1)
                break
            result += char
        return result

    def tell(self) -> int:
        following = self.next
        return self.index - (0 if following is None else len(following))

    def seek(self, index: int) -> None:
        self.index = index
        self._advance()

    def error(self, msg: str, offset: int = 0) -> PatternError:
        if not self.istext:
            msg = msg.encode("ascii", "backslashreplace").decode("ascii")
        return error(msg, self.string, self.tell() - offset)

    def checkgroupname(self, name: str, offset: int) -> None:
        if not (self.istext or name.isascii()):
            shown = repr(name).encode("ascii", "backslashreplace").decode("ascii")
            raise self.error(f"bad character in group name {shown}", len(name) + offset)
        if not name.isidentifier():
            raise self.error(f"bad character in group name {name!r}", len(name) + offset)


def _simple_escape(escape: str) -> int:
    """Returns the character a one-letter escape of a control character names, or -1."""
    if escape == "\\a":
        return 7
    if escape == "\\b":
        return 8
    if escape == "\\f":
        return 12
    if escape == "\\n":
        return 10
    if escape == "\\r":
        return 13
    if escape == "\\t":
        return 9
    if escape == "\\v":
        return 11
    if escape == "\\\\":
        return 92
    return -1


def _category_of(escape: str) -> int:
    """Returns the category a class escape such as `\\d` names, or -1."""
    if escape == "\\d":
        return CATEGORY_DIGIT
    if escape == "\\D":
        return CATEGORY_NOT_DIGIT
    if escape == "\\s":
        return CATEGORY_SPACE
    if escape == "\\S":
        return CATEGORY_NOT_SPACE
    if escape == "\\w":
        return CATEGORY_WORD
    if escape == "\\W":
        return CATEGORY_NOT_WORD
    return -1


def _position_of(escape: str) -> int:
    """Returns the position an escape such as `\\A` names, or -1."""
    if escape == "\\A":
        return AT_BEGINNING_STRING
    if escape == "\\b":
        return AT_BOUNDARY
    if escape == "\\B":
        return AT_NON_BOUNDARY
    if escape == "\\z" or escape == "\\Z":
        return AT_END_STRING
    return -1


def _named_character(source: Tokenizer) -> int:
    """Reads the `{NAME}` of a `\\N` escape, which names a character by its Unicode name."""
    if not source.match("{"):
        raise source.error("missing {")
    name = source.getuntil("}", "character name")
    raise source.error(
        f"the escape \\N{{{name}}} is planned for TyPy 0.14 (LIB-44)",
        len(name) + len("\\N{}"),
    )


def _code_escape(source: Tokenizer, escape: str) -> int:
    """Returns the character of a `\\x`, `\\u`, `\\U` or `\\N` escape, or -1 for another."""
    kind = escape[1:2]
    if kind == "x":
        escape += source.getwhile_hex(2)
        if len(escape) != 4:
            raise source.error(f"incomplete escape {escape}", len(escape))
        return int(escape[2:], 16)
    if kind == "u" and source.istext:
        escape += source.getwhile_hex(4)
        if len(escape) != 6:
            raise source.error(f"incomplete escape {escape}", len(escape))
        return int(escape[2:], 16)
    if kind == "U" and source.istext:
        escape += source.getwhile_hex(8)
        if len(escape) != 10:
            raise source.error(f"incomplete escape {escape}", len(escape))
        character = int(escape[2:], 16)
        if character > 0x10FFFF:
            raise source.error(f"bad escape {escape}", len(escape))
        return character
    if kind == "N" and source.istext:
        return _named_character(source)
    return -1


def _class_escape(source: Tokenizer, escape: str) -> tuple[int, int, int]:
    """Reads an escape inside a set and returns the member it names."""
    simple = _simple_escape(escape)
    if simple >= 0:
        return (LITERAL, simple, 0)
    category = _category_of(escape)
    if category >= 0:
        return (CATEGORY, category, 0)
    character = _code_escape(source, escape)
    if character >= 0:
        return (LITERAL, character, 0)
    kind = escape[1:2]
    if _is_octal(kind):
        escape += source.getwhile_octal(2)
        character = int(escape[1:], 8)
        if character > 0o377:
            raise source.error(
                f"octal escape value {escape} outside of range 0-0o377", len(escape)
            )
        return (LITERAL, character, 0)
    if not _is_digit(kind) and len(escape) == 2:
        if _is_ascii_letter(kind):
            raise source.error(f"bad escape {escape}", len(escape))
        return (LITERAL, ord(escape[1]), 0)
    raise source.error(f"bad escape {escape}", len(escape))


def _escape(source: Tokenizer, escape: str, state: State) -> Node:
    """Reads an escape outside a set and returns the node it names."""
    category = _category_of(escape)
    if category >= 0:
        return _set_node([(CATEGORY, category, 0)])
    position = _position_of(escape)
    if position >= 0:
        return Node(AT, position)
    simple = _simple_escape(escape)
    if simple >= 0:
        return Node(LITERAL, simple)
    character = _code_escape(source, escape)
    if character >= 0:
        return Node(LITERAL, character)
    kind = escape[1:2]
    if kind == "0":
        escape += source.getwhile_octal(2)
        return Node(LITERAL, int(escape[1:], 8))
    if _is_digit(kind):
        # An octal escape, or else a reference to a group.
        if _is_digit(source.next):
            following = source.get()
            if following is not None:
                escape += following
            if _is_octal(escape[1]) and _is_octal(escape[2]) and _is_octal(source.next):
                last = source.get()
                if last is not None:
                    escape += last
                character = int(escape[1:], 8)
                if character > 0o377:
                    raise source.error(
                        f"octal escape value {escape} outside of range 0-0o377", len(escape)
                    )
                return Node(LITERAL, character)
        group = int(escape[1:])
        if group < state.groups:
            if not state.checkgroup(group):
                raise source.error("cannot refer to an open group", len(escape))
            state.checklookbehindgroup(group, source)
            return Node(GROUPREF, group)
        raise source.error(f"invalid group reference {group}", len(escape) - 1)
    if len(escape) == 2:
        if _is_ascii_letter(kind):
            raise source.error(f"bad escape {escape}", len(escape))
        return Node(LITERAL, ord(escape[1]))
    raise source.error(f"bad escape {escape}", len(escape))


def _uniq(members: list[tuple[int, int, int]]) -> list[tuple[int, int, int]]:
    found: list[tuple[int, int, int]] = []
    seen: set[tuple[int, int, int]] = set()
    for member in members:
        if member not in seen:
            seen.add(member)
            found.append(member)
    return found


def _parse_sub(source: Tokenizer, state: State, verbose: bool, nested: int) -> SubPattern:
    """Parses an alternation such as `a|b|c`."""
    items: list[SubPattern] = []
    while True:
        items.append(_parse(source, state, verbose, nested + 1, not nested and not items))
        if not source.match("|"):
            break
        if not nested:
            verbose = bool(state.flags & SRE_FLAG_VERBOSE)
    if len(items) == 1:
        return items[0]
    subpattern = SubPattern(state)
    # A prefix all the alternatives share moves out of the branch.
    while True:
        prefix: Node | None = None
        shared = True
        for item in items:
            if not item.data:
                shared = False
                break
            if prefix is None:
                prefix = item.data[0]
            elif not item.data[0].same(prefix):
                shared = False
                break
        if not shared or prefix is None:
            break
        for item in items:
            del item.data[0]
        subpattern.data.append(prefix)
    # Alternatives of one character each become a set.
    members: list[tuple[int, int, int]] = []
    as_set = True
    for item in items:
        if len(item.data) != 1:
            as_set = False
            break
        node = item.data[0]
        if node.op == LITERAL:
            members.append((LITERAL, node.code, 0))
        elif node.op == IN and node.members[0][0] != NEGATE:
            members.extend(node.members)
        else:
            as_set = False
            break
    if as_set:
        subpattern.data.append(_set_node(_uniq(members)))
        return subpattern
    branch = Node(BRANCH)
    branch.branches = items
    subpattern.data.append(branch)
    return subpattern


def _parse_set(source: Tokenizer, subpattern: SubPattern) -> None:
    """Parses a set after its `[`."""
    here = source.tell() - 1
    members: list[tuple[int, int, int]] = []
    negate = source.match("^")
    while True:
        this = source.get()
        if this is None:
            raise source.error("unterminated character set", source.tell() - here)
        if this == "]" and len(members) > 0:
            break
        if this[0] == "\\":
            first = _class_escape(source, this)
        else:
            first = (LITERAL, ord(this), 0)
        if source.match("-"):
            # A possible range.
            that = source.get()
            if that is None:
                raise source.error("unterminated character set", source.tell() - here)
            if that == "]":
                members.append(first)
                members.append((LITERAL, ord("-"), 0))
                break
            if that[0] == "\\":
                second = _class_escape(source, that)
            else:
                second = (LITERAL, ord(that), 0)
            if first[0] != LITERAL or second[0] != LITERAL:
                raise source.error(
                    f"bad character range {this}-{that}", len(this) + 1 + len(that)
                )
            low = first[1]
            high = second[1]
            if high < low:
                raise source.error(
                    f"bad character range {this}-{that}", len(this) + 1 + len(that)
                )
            members.append((RANGE, low, high))
        else:
            members.append(first)
    members = _uniq(members)
    if len(members) == 1 and members[0][0] == LITERAL:
        if negate:
            subpattern.data.append(Node(NOT_LITERAL, members[0][1]))
        else:
            subpattern.data.append(Node(LITERAL, members[0][1]))
        return
    if negate:
        members.insert(0, (NEGATE, 0, 0))
    subpattern.data.append(_set_node(members))


def _parse_repeat(source: Tokenizer, subpattern: SubPattern, this: str) -> bool:
    """Parses a repeat of the last item; returns False when `{` turned out to be a
    literal."""
    here = source.tell()
    low = 0
    high = MAXREPEAT
    if this == "?":
        high = 1
    elif this == "+":
        low = 1
    elif this == "{":
        if source.next == "}":
            subpattern.data.append(Node(LITERAL, ord(this)))
            return False
        lower = ""
        upper = ""
        while _is_digit(source.next):
            digit = source.get()
            if digit is not None:
                lower += digit
        if source.match(","):
            while _is_digit(source.next):
                digit = source.get()
                if digit is not None:
                    upper += digit
        else:
            upper = lower
        if not source.match("}"):
            subpattern.data.append(Node(LITERAL, ord(this)))
            source.seek(here)
            return False
        if lower:
            low = int(lower)
            if low >= MAXREPEAT:
                raise OverflowError("the repetition number is too large")
        if upper:
            high = int(upper)
            if high >= MAXREPEAT:
                raise OverflowError("the repetition number is too large")
            if high < low:
                raise source.error("min repeat greater than max repeat", source.tell() - here)
    if not subpattern.data or subpattern.data[-1].op == AT:
        raise source.error("nothing to repeat", source.tell() - here + len(this))
    last = subpattern.data[-1]
    if last.op in (MIN_REPEAT, MAX_REPEAT, POSSESSIVE_REPEAT):
        raise source.error("multiple repeat", source.tell() - here + len(this))
    item = SubPattern(subpattern.state, [last])
    if last.op == SUBPATTERN and last.code == 0 and not last.low and not last.high:
        body = last.body
        if body is not None:
            item = body
    if source.match("?"):
        subpattern.data[-1] = _repeat_node(MIN_REPEAT, low, high, item)
    elif source.match("+"):
        subpattern.data[-1] = _repeat_node(POSSESSIVE_REPEAT, low, high, item)
    else:
        subpattern.data[-1] = _repeat_node(MAX_REPEAT, low, high, item)
    return True


def _parse(
    source: Tokenizer, state: State, verbose: bool, nested: int, first: bool = False
) -> SubPattern:
    """Parses a sequence of items up to `|`, `)` or the end."""
    subpattern = SubPattern(state)
    while True:
        this = source.next
        if this is None:
            break
        if this == "|" or this == ")":
            break
        source.get()
        if verbose:
            # Whitespace and comments are skipped.
            if this in _WHITESPACE:
                continue
            if this == "#":
                while True:
                    skipped = source.get()
                    if skipped is None or skipped == "\n":
                        break
                continue
        if this[0] == "\\":
            subpattern.data.append(_escape(source, this, state))
        elif this not in _SPECIAL_CHARS:
            subpattern.data.append(Node(LITERAL, ord(this)))
        elif this == "[":
            _parse_set(source, subpattern)
        elif this in _REPEAT_CHARS:
            _parse_repeat(source, subpattern, this)
        elif this == ".":
            subpattern.data.append(Node(ANY))
        elif this == "(":
            verbose = _parse_group(source, state, subpattern, verbose, nested, first)
        elif this == "^":
            subpattern.data.append(Node(AT, AT_BEGINNING))
        elif this == "$":
            subpattern.data.append(Node(AT, AT_END))
    # A group that captures nothing and changes no flag gives its items to the sequence.
    index = len(subpattern.data) - 1
    while index >= 0:
        node = subpattern.data[index]
        body = node.body
        if (
            node.op == SUBPATTERN
            and node.code == 0
            and not node.low
            and not node.high
            and body is not None
        ):
            subpattern.data[index : index + 1] = body.data
        index -= 1
    return subpattern


def _parse_group(
    source: Tokenizer,
    state: State,
    subpattern: SubPattern,
    verbose: bool,
    nested: int,
    first: bool,
) -> bool:
    """Parses what follows a `(`; returns whether verbose mode holds afterwards."""
    start = source.tell() - 1
    capture = True
    atomic = False
    name: str | None = None
    add_flags = 0
    del_flags = 0
    if source.match("?"):
        char = source.get()
        if char is None:
            raise source.error("unexpected end of pattern")
        if char == "P":
            if source.match("<"):
                name = source.getuntil(">", "group name")
                source.checkgroupname(name, 1)
            elif source.match("="):
                reference = source.getuntil(")", "group name")
                source.checkgroupname(reference, 1)
                group = state.groupdict.get(reference)
                if group is None:
                    raise source.error(f"unknown group name {reference!r}", len(reference) + 1)
                if not state.checkgroup(group):
                    raise source.error("cannot refer to an open group", len(reference) + 1)
                state.checklookbehindgroup(group, source)
                subpattern.data.append(Node(GROUPREF, group))
                return verbose
            else:
                following = source.get()
                if following is None:
                    raise source.error("unexpected end of pattern")
                raise source.error("unknown extension ?P" + following, len(following) + 2)
        elif char == ":":
            capture = False
        elif char == "#":
            while True:
                if source.next is None:
                    raise source.error(
                        "missing ), unterminated comment", source.tell() - start
                    )
                if source.get() == ")":
                    break
            return verbose
        elif char in ("=", "!", "<"):
            _parse_assertion(source, state, subpattern, char, (verbose, nested, start))
            return verbose
        elif char == "(":
            _parse_conditional(source, state, subpattern, verbose, nested, start)
            return verbose
        elif char == ">":
            capture = False
            atomic = True
        elif _flag(char) != 0 or char == "-":
            flags = _parse_flags(source, state, char)
            if flags is None:
                if not first or len(subpattern.data) > 0:
                    raise source.error(
                        "global flags not at the start of the expression",
                        source.tell() - start,
                    )
                return bool(state.flags & SRE_FLAG_VERBOSE)
            add_flags, del_flags = flags
            capture = False
        else:
            raise source.error("unknown extension ?" + char, len(char) + 1)
    group = 0
    if capture:
        try:
            group = state.opengroup(name)
        except error as failure:
            raise source.error(failure.msg, len(name or "") + 1) from None
    sub_verbose = (verbose or bool(add_flags & SRE_FLAG_VERBOSE)) and not (
        del_flags & SRE_FLAG_VERBOSE
    )
    body = _parse_sub(source, state, sub_verbose, nested + 1)
    if not source.match(")"):
        raise source.error("missing ), unterminated subpattern", source.tell() - start)
    if group:
        state.closegroup(group, body)
    if atomic:
        node = Node(ATOMIC_GROUP)
        node.body = body
        subpattern.data.append(node)
    else:
        subpattern.data.append(_group_node(group, add_flags, del_flags, body))
    return verbose


def _parse_assertion(
    source: Tokenizer,
    state: State,
    subpattern: SubPattern,
    char: str,
    where: tuple[bool, int, int],
) -> None:
    """Parses a lookahead or a lookbehind after its `(?=`, `(?!` or `(?<`."""
    verbose, nested, start = where
    direction = 1
    lookbehindgroups: int | None = None
    if char == "<":
        following = source.get()
        if following is None:
            raise source.error("unexpected end of pattern")
        if following not in ("=", "!"):
            raise source.error("unknown extension ?<" + following, len(following) + 2)
        char = following
        direction = -1
        lookbehindgroups = state.lookbehindgroups
        if lookbehindgroups is None:
            state.lookbehindgroups = state.groups
    body = _parse_sub(source, state, verbose, nested + 1)
    if direction < 0 and lookbehindgroups is None:
        state.lookbehindgroups = None
    if not source.match(")"):
        raise source.error("missing ), unterminated subpattern", source.tell() - start)
    if char == "=":
        node = Node(ASSERT, direction)
        node.body = body
        subpattern.data.append(node)
    elif body:
        node = Node(ASSERT_NOT, direction)
        node.body = body
        subpattern.data.append(node)
    else:
        subpattern.data.append(Node(FAILURE))


def _parse_conditional(
    source: Tokenizer,
    state: State,
    subpattern: SubPattern,
    verbose: bool,
    nested: int,
    start: int,
) -> None:
    """Parses a conditional group after its `(?(`."""
    condname = source.getuntil(")", "group name")
    if not (condname.isdecimal() and condname.isascii()):
        source.checkgroupname(condname, 1)
        found = state.groupdict.get(condname)
        if found is None:
            raise source.error(f"unknown group name {condname!r}", len(condname) + 1)
        condgroup = found
    else:
        condgroup = int(condname)
        if not condgroup:
            raise source.error("bad group number", len(condname) + 1)
        if condgroup >= MAXGROUPS:
            raise source.error(f"invalid group reference {condgroup}", len(condname) + 1)
        if condgroup not in state.grouprefpos:
            state.grouprefpos[condgroup] = source.tell() - len(condname) - 1
    state.checklookbehindgroup(condgroup, source)
    item_yes = _parse(source, state, verbose, nested + 1)
    item_no: SubPattern | None = None
    if source.match("|"):
        item_no = _parse(source, state, verbose, nested + 1)
        if source.next == "|":
            raise source.error("conditional backref with more than two branches")
    if not source.match(")"):
        raise source.error("missing ), unterminated subpattern", source.tell() - start)
    node = Node(GROUPREF_EXISTS, condgroup)
    node.body = item_yes
    node.orelse = item_no
    subpattern.data.append(node)


def _parse_flags(source: Tokenizer, state: State, char: str) -> tuple[int, int] | None:
    """Parses inline flags; returns those a group turns on and off, or None for flags of
    the whole pattern."""
    add_flags = 0
    del_flags = 0
    current: str | None = char
    if char != "-":
        while True:
            letter = current if current is not None else ""
            flag = _flag(letter)
            if source.istext:
                if letter == "L":
                    raise source.error(
                        "bad inline flags: cannot use 'L' flag with a str pattern"
                    )
            elif letter == "u":
                raise source.error(
                    "bad inline flags: cannot use 'u' flag with a bytes pattern"
                )
            add_flags |= flag
            if (flag & TYPE_FLAGS) != 0 and (add_flags & TYPE_FLAGS) != flag:
                raise source.error(
                    "bad inline flags: flags 'a', 'u' and 'L' are incompatible"
                )
            current = source.get()
            if current is None:
                raise source.error("missing -, : or )")
            if current in (")", "-", ":"):
                break
            if not _flag(current):
                message = "unknown flag" if current.isalpha() else "missing -, : or )"
                raise source.error(message, len(current))
    if current == ")":
        state.flags |= add_flags
        return None
    if add_flags & GLOBAL_FLAGS:
        raise source.error("bad inline flags: cannot turn on global flag", 1)
    if current == "-":
        current = source.get()
        if current is None:
            raise source.error("missing flag")
        if not _flag(current):
            message = "unknown flag" if current.isalpha() else "missing flag"
            raise source.error(message, len(current))
        while True:
            flag = _flag(current if current is not None else "")
            if flag & TYPE_FLAGS:
                raise source.error(
                    "bad inline flags: cannot turn off flags 'a', 'u' and 'L'"
                )
            del_flags |= flag
            current = source.get()
            if current is None:
                raise source.error("missing :")
            if current == ":":
                break
            if not _flag(current):
                message = "unknown flag" if current.isalpha() else "missing :"
                raise source.error(message, len(current))
    if del_flags & GLOBAL_FLAGS:
        raise source.error("bad inline flags: cannot turn off global flag", 1)
    if add_flags & del_flags:
        raise source.error("bad inline flags: flag turned on and off", 1)
    return (add_flags, del_flags)


def fix_flags(istext: bool, flags: int) -> int:
    """Returns the flags of a pattern of str or bytes, checked and with UNICODE the default
    of str."""
    if istext:
        if flags & SRE_FLAG_LOCALE:
            raise ValueError("cannot use LOCALE flag with a str pattern")
        if not flags & SRE_FLAG_ASCII:
            flags |= SRE_FLAG_UNICODE
        elif flags & SRE_FLAG_UNICODE:
            raise ValueError("ASCII and UNICODE flags are incompatible")
    else:
        if flags & SRE_FLAG_UNICODE:
            raise ValueError("cannot use UNICODE flag with a bytes pattern")
        if flags & SRE_FLAG_LOCALE and flags & SRE_FLAG_ASCII:
            raise ValueError("ASCII and LOCALE flags are incompatible")
    return flags


def parse(text: str, original: str | bytes, istext: bool, flags: int) -> SubPattern:
    """Parses a pattern, given as `text`, decoded from `original` when that is bytes."""
    source = Tokenizer(text, original, istext)
    state = State()
    state.flags = flags
    parsed = _parse_sub(source, state, bool(flags & SRE_FLAG_VERBOSE), 0)
    parsed.state.flags = fix_flags(istext, parsed.state.flags)
    if source.next is not None:
        raise source.error("unbalanced parenthesis")
    for group in parsed.state.grouprefpos:
        if group >= parsed.state.groups:
            raise error(
                f"invalid group reference {group}", original, parsed.state.grouprefpos[group]
            )
    if flags & SRE_FLAG_DEBUG:
        parsed.dump()
    return parsed


def parse_template(
    text: str, original: str | bytes, istext: bool, groups: int, groupindex: dict[str, int]
) -> tuple[list[str], list[int]]:
    """Parses the template of `re.sub`: returns its literals, one more than its group
    references, which come between them."""
    source = Tokenizer(text, original, istext)
    literals: list[str] = []
    references: list[int] = []
    literal: list[str] = []

    def addgroup(index: int, position: int) -> None:
        if index > groups:
            raise source.error(f"invalid group reference {index}", position)
        literals.append("".join(literal))
        literal.clear()
        references.append(index)

    while True:
        this = source.get()
        if this is None:
            break
        if this[0] != "\\":
            literal.append(this)
            continue
        kind = this[1]
        if kind == "g":
            if not source.match("<"):
                raise source.error("missing <")
            name = source.getuntil(">", "group name")
            if not (name.isdecimal() and name.isascii()):
                source.checkgroupname(name, 1)
                found = groupindex.get(name)
                if found is None:
                    raise IndexError(f"unknown group name {name!r}")
                index = found
            else:
                index = int(name)
                if index >= MAXGROUPS:
                    raise source.error(f"invalid group reference {index}", len(name) + 1)
            addgroup(index, len(name) + 1)
        elif kind == "0":
            if _is_octal(source.next):
                following = source.get()
                if following is not None:
                    this += following
                if _is_octal(source.next):
                    last = source.get()
                    if last is not None:
                        this += last
            literal.append(chr(int(this[1:], 8) & 0xFF))
        elif _is_digit(kind):
            isoctal = False
            if _is_digit(source.next):
                following = source.get()
                if following is not None:
                    this += following
                if _is_octal(kind) and _is_octal(this[2]) and _is_octal(source.next):
                    last = source.get()
                    if last is not None:
                        this += last
                    isoctal = True
                    character = int(this[1:], 8)
                    if character > 0o377:
                        raise source.error(
                            f"octal escape value {this} outside of range 0-0o377", len(this)
                        )
                    literal.append(chr(character))
            if not isoctal:
                addgroup(int(this[1:]), len(this) - 1)
        else:
            simple = _simple_escape(this)
            if simple >= 0:
                literal.append(chr(simple))
            else:
                if _is_ascii_letter(kind):
                    raise source.error(f"bad escape {this}", len(this))
                literal.append(this)
    literals.append("".join(literal))
    return (literals, references)
