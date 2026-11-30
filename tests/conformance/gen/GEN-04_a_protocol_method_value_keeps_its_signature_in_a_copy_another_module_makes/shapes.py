from typing import Protocol


class Shape(Protocol):
    def area(self, scale: int) -> float: ...


def use(shape: Shape) -> float:
    measure = shape.area
    return measure(2)
