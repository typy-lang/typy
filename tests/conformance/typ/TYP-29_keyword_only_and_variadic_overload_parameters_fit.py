# typy-test: TYP-29
# typy-expect: accepted
# A keyword-only overload parameter fits an implementation parameter that takes keywords
# too, and an overload's `*args` fits the implementation's by their items.
from typing import Any, overload


@overload
def count_from(*, step: int) -> int: ...
@overload
def count_from(start: int, step: int) -> int: ...
def count_from(start: int = 0, step: int = 1) -> int:
    return start + step


@overload
def first(*values: int) -> int: ...
@overload
def first(*values: str) -> str: ...
def first(*values: Any) -> Any:
    return values[0]


print(count_from(step=2) + 1, count_from(1, 2), first(1, 2) + 1, first("a", "b").upper())
