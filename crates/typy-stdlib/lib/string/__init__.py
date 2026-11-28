"""A collection of string constants.

Public module variables:

whitespace -- a string containing all ASCII whitespace
ascii_lowercase -- a string containing all ASCII lowercase letters
ascii_uppercase -- a string containing all ASCII uppercase letters
ascii_letters -- a string containing all ASCII letters
digits -- a string containing all ASCII decimal digits
hexdigits -- a string containing all ASCII hexadecimal digits
octdigits -- a string containing all ASCII octal digits
punctuation -- a string containing all ASCII punctuation characters
printable -- a string containing all ASCII characters considered printable

"""

import re
from collections.abc import Mapping
from typing import ClassVar

__all__ = [
    "ascii_letters",
    "ascii_lowercase",
    "ascii_uppercase",
    "capwords",
    "digits",
    "hexdigits",
    "octdigits",
    "printable",
    "punctuation",
    "whitespace",
    "Template",
]

whitespace = " \t\n\r\v\f"
ascii_lowercase = "abcdefghijklmnopqrstuvwxyz"
ascii_uppercase = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
ascii_letters = ascii_lowercase + ascii_uppercase
digits = "0123456789"
hexdigits = digits + "abcdef" + "ABCDEF"
octdigits = "01234567"
punctuation = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
printable = digits + ascii_letters + punctuation + whitespace


def capwords(s: str, sep: str | None = None) -> str:
    """capwords(s [,sep]) -> string

    Split the argument into words using split, capitalize each
    word using capitalize, and join the capitalized words using
    join.  If the optional second argument sep is absent or None,
    runs of whitespace characters are replaced by a single space
    and leading and trailing whitespace are removed, otherwise
    sep is used to split and join the words.

    """
    words = s.split() if sep is None else s.split(sep)
    joiner = sep if sep else " "
    return joiner.join([word.capitalize() for word in words])


def _value[V](name: str, mapping: Mapping[str, V] | None, kws: dict[str, V]) -> V:
    """Returns the value of a placeholder: from the keywords first, then the mapping."""
    if name in kws:
        return kws[name]
    if mapping is None:
        raise KeyError(name)
    return mapping[name]


class Template:
    """A string class for supporting $-substitutions."""

    delimiter: ClassVar[str] = "$"
    # r'[a-z]' matches to non-ASCII letters when used with IGNORECASE, but
    # without the ASCII flag.  We can't add re.ASCII to flags because of
    # backward compatibility.  So we use the ?a local flag and [a-z] pattern.
    # See https://bugs.python.org/issue31672
    idpattern: ClassVar[str] = r"(?a:[_a-z][_a-z0-9]*)"
    braceidpattern: ClassVar[str | None] = None
    flags: ClassVar[int | None] = None  # default: re.IGNORECASE
    # A class's own pattern, as text or compiled; None makes it from the delimiter and the
    # patterns of identifiers when the template is first used.
    pattern: ClassVar[str | re.Pattern[str] | None] = None

    def __init__(self, template: str) -> None:
        self.template = template

    def _regex(self) -> re.Pattern[str]:
        """Returns the compiled pattern of the template's class."""
        own = self.pattern
        if isinstance(own, re.Pattern):
            return own
        if own is None:
            delim = re.escape(self.delimiter)
            id = self.idpattern
            bid = self.braceidpattern or self.idpattern
            own = fr"""
            {delim}(?:
              (?P<escaped>{delim})  |   # Escape sequence of two delimiters
              (?P<named>{id})       |   # delimiter and a Python identifier
              {{(?P<braced>{bid})}} |   # delimiter and a braced identifier
              (?P<invalid>)             # Other ill-formed delimiter exprs
            )
            """
        flags = self.flags
        if flags is None:
            flags = int(re.IGNORECASE)
        return re.compile(own, flags | int(re.VERBOSE))

    # Search for $$, $identifier, ${identifier}, and any bare $'s

    def _invalid(self, found: re.Match[str]) -> None:
        i = found.start("invalid")
        lines = self.template[:i].splitlines(keepends=True)
        if not lines:
            colno = 1
            lineno = 1
        else:
            colno = i - len("".join(lines[:-1]))
            lineno = len(lines)
        raise ValueError("Invalid placeholder in string: line %d, col %d" % (lineno, colno))

    def substitute[V](self, mapping: Mapping[str, V] | None = None, /, **kws: V) -> str:
        """Returns the template with each placeholder replaced by its value, raising
        KeyError for a name with no value and ValueError for a placeholder of no form."""
        regex = self._regex()

        def convert(found: re.Match[str]) -> str:
            named = found.group("named") or found.group("braced")
            if named is not None:
                name: str = named
                return str(_value(name, mapping, kws))
            if found.group("escaped") is not None:
                return self.delimiter
            if found.group("invalid") is not None:
                self._invalid(found)
            raise ValueError("Unrecognized named group in pattern", regex)

        return regex.sub(convert, self.template)

    def safe_substitute[V](self, mapping: Mapping[str, V] | None = None, /, **kws: V) -> str:
        """Returns the template with each placeholder that has a value replaced by it, and
        every other placeholder left as it is written."""
        regex = self._regex()

        def convert(found: re.Match[str]) -> str:
            named = found.group("named") or found.group("braced")
            if named is not None:
                name: str = named
                if name in kws:
                    return str(kws[name])
                table = mapping
                if table is not None and name in table:
                    return str(table[name])
                return found.group()
            if found.group("escaped") is not None:
                return self.delimiter
            if found.group("invalid") is not None:
                return found.group()
            raise ValueError("Unrecognized named group in pattern", regex)

        return regex.sub(convert, self.template)

    def is_valid(self) -> bool:
        """Returns whether the template has no placeholder of no form."""
        regex = self._regex()
        for found in regex.finditer(self.template):
            if found.group("invalid") is not None:
                return False
            if (
                found.group("named") is None
                and found.group("braced") is None
                and found.group("escaped") is None
            ):
                # If all the groups are None, there must be another group we're not expecting
                raise ValueError("Unrecognized named group in pattern", regex)
        return True

    def get_identifiers(self) -> list[str]:
        """Returns the identifiers the template's placeholders name, each once, in order."""
        regex = self._regex()
        ids: list[str] = []
        for found in regex.finditer(self.template):
            named = found.group("named") or found.group("braced")
            if named is not None and named not in ids:
                # add a named group only the first time it appears
                ids.append(named)
            elif named is None and found.group("invalid") is None and found.group("escaped") is None:
                # If all the groups are None, there must be another group we're not expecting
                raise ValueError("Unrecognized named group in pattern", regex)
        return ids
