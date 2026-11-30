# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Shape:
    def __init__(self, size: int) -> None:
        self.size = size

    @staticmethod
    def larger(first: Self, second: Self) -> Self:
        return first if first.size >= second.size else second


class Circle(Shape):
    def label(self) -> str:
        return f"circle {self.size}"


print(Circle.larger(Circle(1), Circle(3)).label())
