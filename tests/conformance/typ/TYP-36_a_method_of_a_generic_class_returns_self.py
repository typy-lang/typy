# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def same(self) -> Self:
        return self


class IntBox(Box[int]):
    def doubled(self) -> int:
        return self.item * 2


print(Box("a").same().item, IntBox(4).same().doubled())
