# typy-test: TYP-36
# typy-expect: accepted
from typing import Protocol, Self


class Scalable(Protocol):
    def scaled(self, factor: int) -> Self: ...

    def size(self) -> int: ...


class Length:
    def __init__(self, size: int) -> None:
        self.size_of = size

    def scaled(self, factor: int) -> Self:
        self.size_of = self.size_of * factor
        return self

    def size(self) -> int:
        return self.size_of


class Area:
    def __init__(self, side: int) -> None:
        self.side = side

    def scaled(self, factor: int) -> "Area":
        return Area(self.side * factor)

    def size(self) -> int:
        return self.side * self.side


def twice(item: Scalable) -> Scalable:
    return item.scaled(2)


held: list[Scalable] = [Length(3), Area(2)]
print([twice(each).size() for each in held], [each.scaled(3).size() for each in held])
