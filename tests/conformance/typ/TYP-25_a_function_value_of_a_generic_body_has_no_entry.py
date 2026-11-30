# typy-test: TYP-25, GEN-03
# typy-expect: accepted
# A program that calls an `Any` value gives each function value an entry an `Any` call runs;
# a `lambda` in a method of a generic class is checked and never run, so it has none, while
# the same `lambda` in each copy does.
from collections.abc import Callable
from typing import Any


class Ranked[T]:
    def __init__(self, items: list[tuple[T, int]]) -> None:
        self.items = items

    def best(self) -> list[tuple[T, int]]:
        return sorted(self.items, key=lambda pair: pair[1], reverse=True)

    def first(self) -> tuple[T, int]:
        made: Callable[[], tuple[T, int]] = lambda: self.items[0]
        return made()


number: Any = 3
step: Callable[[int], int] = number
print(Ranked([("a", 1), ("b", 2)]).best(), Ranked([("c", 3)]).first())
try:
    step(1)
except TypeError as error:
    print(error)
