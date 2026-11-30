# typy-test: GEN-01
# typy-expect: accepted
# A named tuple given for a type parameter that stands alone solves it as its own class, so
# the result keeps its fields.
from typing import NamedTuple


class Point(NamedTuple):
    x: int
    y: list[int]


def same[T](value: T) -> T:
    return value


point = same(Point(1, [2]))
print(point.y, point.x, type(point).__name__)
