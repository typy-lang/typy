# typy-test: CLS-27
# typy-expect: accepted
# A named tuple that defines `__eq__` keeps the hash of its tuple, as CPython's does.
from typing import NamedTuple


class Point(NamedTuple):
    x: int
    y: int

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Point) and self.x == other.x


first, second = Point(1, 2), Point(1, 3)
print(hash(first) == hash((1, 2)), first == second, len({first, second}))
