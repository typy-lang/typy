# typy-test: TYP-35
# typy-expect: accepted
# A call that unpacks with `*` or `**` takes the overload the values it unpacks fit.
from typing import overload


@overload
def join(a: int, b: int) -> int: ...


@overload
def join(a: str, b: str) -> str: ...


def join(a: int | str, b: int | str) -> int | str:
    if isinstance(a, int) and isinstance(b, int):
        return a + b
    return str(a) + str(b)


pair = (1, 2)
names = {"a": "x", "b": "y"}
print(join(*pair) + 1, join(**names).upper())
