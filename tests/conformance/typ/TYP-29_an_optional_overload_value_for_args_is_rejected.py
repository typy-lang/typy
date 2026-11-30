# typy-test: TYP-29
# typy-expect: rejected E0432 at 10:1
# `*args` holds only the values a call gives, so it has no default for a positional-only
# value an overload lets a call leave out.
from typing import overload


@overload
def total(a: int, b: int = ..., /) -> int: ...
def total(*values: int) -> int:
    return sum(values)
