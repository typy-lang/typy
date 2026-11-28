# typy-test: TYP-36
# typy-expect: accepted
from typing import Protocol, Self


class Ordered(Protocol):
    def before(self, other: Self) -> bool: ...


class Score:
    def __init__(self, points: int) -> None:
        self.points = points

    def before(self, other: Self) -> bool:
        return self.points < other.points


def least[T: Ordered](items: list[T]) -> T:
    best = items[0]
    for item in items[1:]:
        if item.before(best):
            best = item
    return best


print(least([Score(4), Score(2), Score(7)]).points)
