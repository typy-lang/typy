# typy-test: TYP-35
# typy-expect: accepted
# A generic implementation runs as a copy for the overload a call takes, whose parameters
# have that overload's types, so the code a test of them rules out for that overload is
# neither checked nor compiled; a call in a generic function's body is checked again in
# each copy of it.
from collections.abc import Callable, Sequence
from typing import overload


@overload
def count_below[T](items: Sequence[T], limit: T, *, key: None = None) -> int: ...
@overload
def count_below[T, K](items: Sequence[T], limit: K, *, key: Callable[[T], K]) -> int: ...
def count_below[T, K](
    items: Sequence[T], limit: K, *, key: Callable[[T], K] | None = None
) -> int:
    if key is None:
        return sum(1 for item in items if item < limit)
    return sum(1 for item in items if key(item) < limit)


@overload
def largest[T](items: list[T], *, key: None = None) -> T: ...
@overload
def largest[T, K](items: list[T], *, key: Callable[[T], K]) -> T: ...
def largest[T, K](items: list[T], *, key: Callable[[T], K] | None = None) -> T:
    best = items[0]
    for item in items[1:]:
        if key is None:
            if best < item:
                best = item
        elif key(best) < key(item):
            best = item
    return best


def below_each[T](items: Sequence[T], limits: list[T]) -> list[int]:
    return [count_below(items, limit) for limit in limits]


class Point:
    def __init__(self, x: int, y: int) -> None:
        self.x = x
        self.y = y


points = [Point(1, 5), Point(3, 2), Point(2, 9)]
print(count_below([1, 5, 3], 4), count_below(points, 3, key=lambda point: point.x))
print(largest([3, 8, 1]), largest(points, key=lambda point: point.y).y)
print(largest(["b", "a"], key=None), below_each((4, 1, 7), [2, 5, 8]))
