# typy-test: TYP-36
# typy-expect: accepted
from typing import Protocol, Self


class Grouped(Protocol):
    def members(self) -> list[Self]: ...


class Team:
    def __init__(self, name: str) -> None:
        self.name = name

    def members(self) -> list[Self]:
        return [self, self]


def count(group: Grouped) -> int:
    return len(group.members())


held: list[Grouped] = [Team("a")]
print(count(Team("b")), len(held[0].members()))
