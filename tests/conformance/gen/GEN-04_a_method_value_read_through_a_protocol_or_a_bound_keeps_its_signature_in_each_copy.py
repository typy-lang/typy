# typy-test: GEN-04, FUN-09
# typy-expect: accepted
from typing import Protocol


class Shape(Protocol):
    def area(self, scale: int) -> float: ...


class Square:
    def area(self, scale: int, extra: int = 0) -> float:
        return 1.0 * scale + extra


class Circle:
    def area(self, scale: int) -> float:
        return 3.0 * scale


class Base:
    def size(self, factor: int) -> int:
        return factor


class Wide(Base):
    def size(self, factor: int, margin: int = 1) -> int:
        return factor + margin


def use(shape: Shape) -> float:
    measure = shape.area
    held = shape
    again = held.area
    return measure(2) + again(3)


def sized[T: Base](item: T) -> int:
    measure = item.size
    return measure(4)


def later(shape: Shape) -> float:
    def inner() -> float:
        measure = shape.area
        return measure(5)

    return inner()


print(use(Square()), use(Circle()), sized(Base()), sized(Wide()))
print(later(Square()), later(Circle()))
