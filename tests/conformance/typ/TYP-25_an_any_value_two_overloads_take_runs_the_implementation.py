# typy-test: TYP-25, TYP-29
# typy-expect: accepted
# An `Any` value two overloads take may be either's when the program runs, so the call runs
# the implementation with the value and gives `Any`, as CPython runs it.
from typing import Any, overload


@overload
def double(value: int) -> int: ...
@overload
def double(value: str) -> str: ...
def double(value: int | str) -> int | str:
    if isinstance(value, int):
        return value * 2
    return value + value


def held(x: Any) -> Any:
    return x


a: Any = held("ab")
b: Any = held(21)
print(double(a), double(b), double(3), double("x"))
r = double(a)
print(r.upper())
