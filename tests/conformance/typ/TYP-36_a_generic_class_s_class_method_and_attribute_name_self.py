# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item
        self.next: Self | None = None

    @classmethod
    def of(cls, item: T) -> Self:
        return cls(item)

    def chain(self, other: Self) -> Self:
        self.next = other
        return self


first = Box.of(1).chain(Box(2))
print(first.item, first.next.item if first.next is not None else 0, Box[str].of("a").item)
