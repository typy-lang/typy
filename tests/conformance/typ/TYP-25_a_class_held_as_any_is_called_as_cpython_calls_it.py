# typy-test: TYP-25
# typy-expect: accepted
# A class held as `Any` is called as CPython calls it: its `__init__` binds the arguments,
# also by keyword and into `*args` and `**kwargs`, with CPython's `TypeError` for a call that
# does not fit, which counts `self` as CPython counts it; a class without `__init__` takes no
# arguments. An attribute and a class variable of the instance read through `Any` (ADR-0128).
from typing import Any


class Point:
    def __init__(self, x: int, y: int = 0, *, label: str = "p") -> None:
        self.x = x
        self.y = y
        self.label = label

    def __repr__(self) -> str:
        return f"Point({self.x}, {self.y}, {self.label!r})"


class Counter:
    def __init__(self, start: int, *steps: int, **names: str) -> None:
        self.value = start + sum(steps)
        self.names = names


factory: Any = Point
print(factory(1), factory(2, 3), factory(4, label="q"))
made: Any = Counter
counter = made(1, 2, 3, a="x")
print(counter.value, counter.names)
attempts: list[list[Any]] = [[], [1, 2, 3]]
for attempt in attempts:
    try:
        print(factory(*attempt))
    except TypeError as error:
        print("TypeError", error)
try:
    factory(1, z=2)
except TypeError as error:
    print("TypeError", error)


class Empty:
    kind = "empty"


plain: Any = Empty
print(plain().kind)
try:
    plain(1)
except TypeError as error:
    print("TypeError", error)
