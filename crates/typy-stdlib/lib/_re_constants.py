"""The operators, positions, categories and flags the compiled code of a regular expression
uses, and the error a pattern that does not compile raises (LIB-35).

CPython keeps these in `re._constants`; an operator here is its plain `int`, and `OPCODES`,
`ATCODES` and `CHCODES` give the names `re.DEBUG` prints.
"""

from __future__ import annotations

__all__ = [
    "ANY",
    "ANY_ALL",
    "ASSERT",
    "ASSERT_NOT",
    "AT",
    "ATCODES",
    "AT_BEGINNING",
    "AT_BEGINNING_LINE",
    "AT_BEGINNING_STRING",
    "AT_BOUNDARY",
    "AT_END",
    "AT_END_LINE",
    "AT_END_STRING",
    "AT_LOC_BOUNDARY",
    "AT_LOC_NON_BOUNDARY",
    "AT_NON_BOUNDARY",
    "AT_UNI_BOUNDARY",
    "AT_UNI_NON_BOUNDARY",
    "ATOMIC_GROUP",
    "BIGCHARSET",
    "BRANCH",
    "CATEGORY",
    "CATEGORY_DIGIT",
    "CATEGORY_LINEBREAK",
    "CATEGORY_LOC_NOT_WORD",
    "CATEGORY_LOC_WORD",
    "CATEGORY_NOT_DIGIT",
    "CATEGORY_NOT_LINEBREAK",
    "CATEGORY_NOT_SPACE",
    "CATEGORY_NOT_WORD",
    "CATEGORY_SPACE",
    "CATEGORY_UNI_DIGIT",
    "CATEGORY_UNI_LINEBREAK",
    "CATEGORY_UNI_NOT_DIGIT",
    "CATEGORY_UNI_NOT_LINEBREAK",
    "CATEGORY_UNI_NOT_SPACE",
    "CATEGORY_UNI_NOT_WORD",
    "CATEGORY_UNI_SPACE",
    "CATEGORY_UNI_WORD",
    "CATEGORY_WORD",
    "CHARSET",
    "CHCODES",
    "FAILURE",
    "GROUPREF",
    "GROUPREF_EXISTS",
    "GROUPREF_IGNORE",
    "GROUPREF_LOC_IGNORE",
    "GROUPREF_UNI_IGNORE",
    "IN",
    "INFO",
    "IN_IGNORE",
    "IN_LOC_IGNORE",
    "IN_UNI_IGNORE",
    "JUMP",
    "LITERAL",
    "LITERAL_IGNORE",
    "LITERAL_LOC_IGNORE",
    "LITERAL_UNI_IGNORE",
    "MAGIC",
    "MARK",
    "MAXGROUPS",
    "MAXREPEAT",
    "MAX_REPEAT",
    "MAX_UNTIL",
    "MIN_REPEAT",
    "MIN_REPEAT_ONE",
    "MIN_UNTIL",
    "NEGATE",
    "NOT_LITERAL",
    "NOT_LITERAL_IGNORE",
    "NOT_LITERAL_LOC_IGNORE",
    "NOT_LITERAL_UNI_IGNORE",
    "OPCODES",
    "POSSESSIVE_REPEAT",
    "POSSESSIVE_REPEAT_ONE",
    "RANGE",
    "RANGE_UNI_IGNORE",
    "REPEAT",
    "REPEAT_ONE",
    "SRE_FLAG_ASCII",
    "SRE_FLAG_DEBUG",
    "SRE_FLAG_DOTALL",
    "SRE_FLAG_IGNORECASE",
    "SRE_FLAG_LOCALE",
    "SRE_FLAG_MULTILINE",
    "SRE_FLAG_UNICODE",
    "SRE_FLAG_VERBOSE",
    "SRE_INFO_CHARSET",
    "SRE_INFO_LITERAL",
    "SRE_INFO_PREFIX",
    "SUBPATTERN",
    "SUCCESS",
    "at_multiline",
    "at_locale",
    "at_unicode",
    "category_locale",
    "category_negated",
    "category_unicode",
    "PatternError",
    "error",
]

MAGIC = 20230612

# A repeat without an upper bound has this one, the largest 32-bit code word.
MAXREPEAT = 4294967295
MAXGROUPS = 1073741823


# The class is named `PatternError` from Python 3.13, which a program reads from that floor
# (LIB-32); `error` names it in every version.
class PatternError(Exception):
    """Raised for a pattern that does not compile, with the position of the problem.

    Attributes:
        msg: The message without the position.
        pattern: The pattern, or None.
        pos: The index in the pattern where it went wrong, or None.
        lineno: The line of that index, or None.
        colno: The column of that index, or None.
    """

    def __init__(
        self, msg: str, pattern: str | bytes | None = None, pos: int | None = None
    ) -> None:
        self.msg = msg
        self.pattern = pattern
        self.pos = pos
        self.lineno: int | None = None
        self.colno: int | None = None
        text = msg
        if pattern is not None and pos is not None:
            text = f"{msg} at position {pos}"
            if isinstance(pattern, str):
                lineno = pattern.count("\n", 0, pos) + 1
                colno = pos - pattern.rfind("\n", 0, pos)
                several = "\n" in pattern
            else:
                lineno = pattern.count(b"\n", 0, pos) + 1
                colno = pos - pattern.rfind(b"\n", 0, pos)
                several = b"\n" in pattern
            self.lineno = lineno
            self.colno = colno
            if several:
                text = f"{text} (line {lineno}, column {colno})"
        super().__init__(text)


error = PatternError

OPCODES = [
    "FAILURE",
    "SUCCESS",
    "ANY",
    "ANY_ALL",
    "ASSERT",
    "ASSERT_NOT",
    "AT",
    "BRANCH",
    "CATEGORY",
    "CHARSET",
    "BIGCHARSET",
    "GROUPREF",
    "GROUPREF_EXISTS",
    "IN",
    "INFO",
    "JUMP",
    "LITERAL",
    "MARK",
    "MAX_UNTIL",
    "MIN_UNTIL",
    "NOT_LITERAL",
    "NEGATE",
    "RANGE",
    "REPEAT",
    "REPEAT_ONE",
    "SUBPATTERN",
    "MIN_REPEAT_ONE",
    "ATOMIC_GROUP",
    "POSSESSIVE_REPEAT",
    "POSSESSIVE_REPEAT_ONE",
    "GROUPREF_IGNORE",
    "IN_IGNORE",
    "LITERAL_IGNORE",
    "NOT_LITERAL_IGNORE",
    "GROUPREF_LOC_IGNORE",
    "IN_LOC_IGNORE",
    "LITERAL_LOC_IGNORE",
    "NOT_LITERAL_LOC_IGNORE",
    "GROUPREF_UNI_IGNORE",
    "IN_UNI_IGNORE",
    "LITERAL_UNI_IGNORE",
    "NOT_LITERAL_UNI_IGNORE",
    "RANGE_UNI_IGNORE",
    "MIN_REPEAT",
    "MAX_REPEAT",
]

FAILURE = 0
SUCCESS = 1
ANY = 2
ANY_ALL = 3
ASSERT = 4
ASSERT_NOT = 5
AT = 6
BRANCH = 7
CATEGORY = 8
CHARSET = 9
BIGCHARSET = 10
GROUPREF = 11
GROUPREF_EXISTS = 12
IN = 13
INFO = 14
JUMP = 15
LITERAL = 16
MARK = 17
MAX_UNTIL = 18
MIN_UNTIL = 19
NOT_LITERAL = 20
NEGATE = 21
RANGE = 22
REPEAT = 23
REPEAT_ONE = 24
SUBPATTERN = 25
MIN_REPEAT_ONE = 26
ATOMIC_GROUP = 27
POSSESSIVE_REPEAT = 28
POSSESSIVE_REPEAT_ONE = 29
GROUPREF_IGNORE = 30
IN_IGNORE = 31
LITERAL_IGNORE = 32
NOT_LITERAL_IGNORE = 33
GROUPREF_LOC_IGNORE = 34
IN_LOC_IGNORE = 35
LITERAL_LOC_IGNORE = 36
NOT_LITERAL_LOC_IGNORE = 37
GROUPREF_UNI_IGNORE = 38
IN_UNI_IGNORE = 39
LITERAL_UNI_IGNORE = 40
NOT_LITERAL_UNI_IGNORE = 41
RANGE_UNI_IGNORE = 42
# The parser's repeats, which the compiled code writes as REPEAT and its kin.
MIN_REPEAT = 43
MAX_REPEAT = 44

ATCODES = [
    "AT_BEGINNING",
    "AT_BEGINNING_LINE",
    "AT_BEGINNING_STRING",
    "AT_BOUNDARY",
    "AT_NON_BOUNDARY",
    "AT_END",
    "AT_END_LINE",
    "AT_END_STRING",
    "AT_LOC_BOUNDARY",
    "AT_LOC_NON_BOUNDARY",
    "AT_UNI_BOUNDARY",
    "AT_UNI_NON_BOUNDARY",
]

AT_BEGINNING = 0
AT_BEGINNING_LINE = 1
AT_BEGINNING_STRING = 2
AT_BOUNDARY = 3
AT_NON_BOUNDARY = 4
AT_END = 5
AT_END_LINE = 6
AT_END_STRING = 7
AT_LOC_BOUNDARY = 8
AT_LOC_NON_BOUNDARY = 9
AT_UNI_BOUNDARY = 10
AT_UNI_NON_BOUNDARY = 11

CHCODES = [
    "CATEGORY_DIGIT",
    "CATEGORY_NOT_DIGIT",
    "CATEGORY_SPACE",
    "CATEGORY_NOT_SPACE",
    "CATEGORY_WORD",
    "CATEGORY_NOT_WORD",
    "CATEGORY_LINEBREAK",
    "CATEGORY_NOT_LINEBREAK",
    "CATEGORY_LOC_WORD",
    "CATEGORY_LOC_NOT_WORD",
    "CATEGORY_UNI_DIGIT",
    "CATEGORY_UNI_NOT_DIGIT",
    "CATEGORY_UNI_SPACE",
    "CATEGORY_UNI_NOT_SPACE",
    "CATEGORY_UNI_WORD",
    "CATEGORY_UNI_NOT_WORD",
    "CATEGORY_UNI_LINEBREAK",
    "CATEGORY_UNI_NOT_LINEBREAK",
]

CATEGORY_DIGIT = 0
CATEGORY_NOT_DIGIT = 1
CATEGORY_SPACE = 2
CATEGORY_NOT_SPACE = 3
CATEGORY_WORD = 4
CATEGORY_NOT_WORD = 5
CATEGORY_LINEBREAK = 6
CATEGORY_NOT_LINEBREAK = 7
CATEGORY_LOC_WORD = 8
CATEGORY_LOC_NOT_WORD = 9
CATEGORY_UNI_DIGIT = 10
CATEGORY_UNI_NOT_DIGIT = 11
CATEGORY_UNI_SPACE = 12
CATEGORY_UNI_NOT_SPACE = 13
CATEGORY_UNI_WORD = 14
CATEGORY_UNI_NOT_WORD = 15
CATEGORY_UNI_LINEBREAK = 16
CATEGORY_UNI_NOT_LINEBREAK = 17

SRE_FLAG_IGNORECASE = 2
SRE_FLAG_LOCALE = 4
SRE_FLAG_MULTILINE = 8
SRE_FLAG_DOTALL = 16
SRE_FLAG_UNICODE = 32
SRE_FLAG_VERBOSE = 64
SRE_FLAG_DEBUG = 128
SRE_FLAG_ASCII = 256

# The flags of the INFO block that opens compiled code.
SRE_INFO_PREFIX = 1
SRE_INFO_LITERAL = 2
SRE_INFO_CHARSET = 4


def at_multiline(code: int) -> int:
    """Returns the position `code` names under re.MULTILINE."""
    if code == AT_BEGINNING:
        return AT_BEGINNING_LINE
    if code == AT_END:
        return AT_END_LINE
    return code


def at_locale(code: int) -> int:
    """Returns the position `code` names under re.LOCALE."""
    if code == AT_BOUNDARY:
        return AT_LOC_BOUNDARY
    if code == AT_NON_BOUNDARY:
        return AT_LOC_NON_BOUNDARY
    return code


def at_unicode(code: int) -> int:
    """Returns the position `code` names under re.UNICODE."""
    if code == AT_BOUNDARY:
        return AT_UNI_BOUNDARY
    if code == AT_NON_BOUNDARY:
        return AT_UNI_NON_BOUNDARY
    return code


def category_locale(code: int) -> int:
    """Returns the category `code` names under re.LOCALE: only words differ."""
    if code == CATEGORY_WORD:
        return CATEGORY_LOC_WORD
    if code == CATEGORY_NOT_WORD:
        return CATEGORY_LOC_NOT_WORD
    return code


def category_unicode(code: int) -> int:
    """Returns the category `code` names under re.UNICODE."""
    if code <= CATEGORY_NOT_LINEBREAK:
        return code + CATEGORY_UNI_DIGIT
    return code


def category_negated(code: int) -> int:
    """Returns the category of the characters `code` leaves out: digits and non-digits."""
    return code ^ 1
