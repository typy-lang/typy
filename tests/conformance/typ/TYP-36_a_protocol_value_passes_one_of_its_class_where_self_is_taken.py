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


held: list[Ordered] = [Score(3), Score(1)]
print(held[1].before(held[0]), held[0].before(held[1]))
