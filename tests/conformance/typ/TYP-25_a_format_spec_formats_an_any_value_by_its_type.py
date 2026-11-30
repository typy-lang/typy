# typy-test: TYP-25
# typy-expect: accepted
# A format specification in an f-string formats an `Any` value as its type does: an `int`,
# a `bool`, a `float` and a `str` by their own rules, and any other value by
# `object.__format__`, which takes only an empty specification.
from typing import Any


class Plain:
    def __str__(self) -> str:
        return "plain"


values: list[Any] = [3, True, 2.5, "ab", 2**70, None, Plain()]
for value in values:
    try:
        print(f"[{value:>6}]", f"[{value}]", f"[{value!r:>8}]")
    except TypeError as error:
        print(error)
