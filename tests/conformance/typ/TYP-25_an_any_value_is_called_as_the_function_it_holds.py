# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value is called as CPython calls it: a function with defaults, `*args`, a keyword-
# only parameter and `**kwargs`, a `lambda` and a nested function each bind the arguments,
# also those `*` and `**` unpack, and a call that does not fit, or of a value that is not
# callable, raises CPython's `TypeError` (ADR-0128).
from typing import Any


def describe(a: int, b: str = "x", *rest: int, key: bool = False, **extra: float) -> str:
    return f"{a} {b} {rest} {key} {extra}"


def twice(value: int) -> int:
    return value * 2


def outer() -> Any:
    base = 10

    def add(value: int) -> int:
        return base + value

    return add


handlers: dict[str, Any] = {"describe": describe, "twice": twice}
call: Any = handlers["describe"]
print(call(1))
print(call(1, "y", 2, 3, key=True, z=1.5))
print(call(b="q", a=4))
print(handlers["twice"](21))
shift: Any = lambda value: value + 1
print(shift(41))
adder: Any = outer()
print(adder(5))
packed: list[Any] = [1, "y", 7]
print(call(*packed))
options: dict[str, Any] = {"key": True}
print(call(2, **options))
attempts: list[list[Any]] = [[], [1, "y", 3]]
for arguments in attempts:
    try:
        print(call(*arguments))
    except TypeError as error:
        print("TypeError", error)
number: Any = 5
try:
    number(1)
except TypeError as error:
    print("TypeError", error)
