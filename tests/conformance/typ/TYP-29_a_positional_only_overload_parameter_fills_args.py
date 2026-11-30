# typy-test: TYP-29
# typy-expect: accepted
# A positional-only parameter of an overload is passed by its place, so the implementation
# takes it with its positional parameter there, whatever its name, or with `*args`.
from typing import overload


@overload
def total(a: int, /) -> int: ...
@overload
def total(a: int, b: int, /, *, scale: int = 1) -> int: ...
@overload
def total(a: str, b: str, /) -> str: ...
def total(*values: int | str, scale: int = 1) -> int | str:
    if isinstance(values[0], str):
        return "".join(str(value) for value in values)
    return sum(value for value in values if isinstance(value, int)) * scale


@overload
def pick(first: int, /) -> int: ...
@overload
def pick(first: str, /) -> str: ...
def pick(item: int | str) -> int | str:
    return item


given = (3, 4)
print(total(1) + 1, total(2, 3, scale=2) + 1, total("a", "b").upper(), total(*given) + 1)
print(pick(5) + 1, pick("x").upper())
