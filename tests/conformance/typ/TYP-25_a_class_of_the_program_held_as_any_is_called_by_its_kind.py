# typy-test: TYP-25
# typy-expect: accepted
# A class of the program held as `Any` is called as CPython calls it: an exception class
# without `__init__` takes any positional arguments, an enum finds its member by value, a
# dataclass calls a field's factory only for a field the call leaves out, and an abstract class
# raises `TypeError` (ADR-0129).
from abc import ABC, abstractmethod
from dataclasses import dataclass, field
from enum import Enum
from typing import Any


class Problem(Exception):
    pass


class Coded(Exception):
    def __init__(self, code: int) -> None:
        super().__init__(f"code {code}")
        self.code = code


class Color(Enum):
    RED = 1
    GREEN = 2


calls = 0


def made() -> list[int]:
    global calls
    calls += 1
    return [calls]


@dataclass
class Bag:
    name: str
    items: list[int] = field(default_factory=made)


class Shade(Enum):
    DARK = "d"
    LIGHT = "l"


class Shape(ABC):
    @abstractmethod
    def area(self) -> float: ...

    @abstractmethod
    def side(self) -> float: ...


problem: Any = Problem
print(type(problem("boom")).__name__, problem("boom", 2))
coded: Any = Coded
print(coded(7).code, coded(code=8))
color: Any = Color
print(color(2), color(Color.RED), color(value=1))
try:
    color(5)
except ValueError as error:
    print("ValueError", error)
bag: Any = Bag
print(bag("x"), bag("y", [9]), bag(name="z"), calls)
shade: Any = Shade
print(shade("l"), shade(Shade.DARK))
try:
    shade("x")
except ValueError as error:
    print("ValueError", error)
shape: Any = Shape
try:
    shape()
except TypeError as error:
    print("TypeError", error)
