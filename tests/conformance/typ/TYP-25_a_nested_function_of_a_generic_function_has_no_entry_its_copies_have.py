# typy-test: TYP-25, GEN-03
# typy-expect: accepted
# A program that calls an `Any` value gives each function value an entry an `Any` call runs.
# A function nested in a generic function or method is checked and never run, so it has no
# entry, even where its signature names no type parameter; the same function in each copy
# has one.
from collections.abc import Callable
from typing import Any


class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def scaled(self, by: float) -> Callable[[float], float]:
        def scale(x: float) -> float:
            return x * by

        return scale


def density[T: (int, float)](data: list[T], h: float) -> Callable[[float], float]:
    def pdf(x: float) -> float:
        return x * h + len(data)

    return pdf


length: Any = len
held: Any = density([1, 2], 0.5)
print(length([1, 2]), held(2.0))
print(density([1, 2], 0.5)(2.0), density([1.5], 1.0)(1.0))
scaler: Any = Box(1).scaled(3.0)
print(scaler(2.0), Box("a").scaled(2.0)(3.0))
