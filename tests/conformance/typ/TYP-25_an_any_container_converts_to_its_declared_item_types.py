# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value passes where a list, a set, a dict or a `tuple[T, ...]` of declared item
# types is expected: a container typed code built is the same object, so a change through
# one name shows through the other, and one of `Any` items is converted item by item, as
# `int`, `float`, `str`, `None`, a class or a nested container (ADR-0127). `Any` pairs
# update a typed dict, and `dict` of them with keywords holds keys of any type.
from typing import Any


class Point:
    def __init__(self, x: int) -> None:
        self.x = x


def numbers(data: Any) -> list[int]:
    return data


def total(values: dict[str, float]) -> float:
    return sum(values.values(), 0.0)


typed: list[int] = [3, 4]
held: Any = typed
same: list[int] = held
typed.append(5)
print(same, numbers([1, 2]))
loose: Any = {"a": 1.5, "b": 2.5}
print(total(loose))
rows: Any = [[1, 2], [3]]
grid: list[list[int]] = rows
print(grid, len(grid[0]))
names: Any = {"x", "y"}
seen: set[str] = names
print(sorted(seen))
points: Any = [Point(1), Point(2)]
kept: list[Point] = points
print([point.x for point in kept])
maybe: Any = [1, None]
optional: list[int | None] = maybe
print(optional)
pairs: Any = (1, 2)
row: tuple[int, ...] = pairs
print(row)
counts: dict[str, int] = {"a": 1}
shared: Any = counts
alias: dict[str, int] = shared
counts["b"] = 2
print(alias)
source: Any = [("a", 1), ("b", 2)]
merged = dict(source, c=3)
merged[4] = "four"
counts.update(source)
print(merged, counts)
