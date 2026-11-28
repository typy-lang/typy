# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Tree:
    def __init__(self) -> None:
        self.kids: list[Self] = []

    def one(self, flag: bool) -> Self | None:
        return self if flag else None

    def two(self) -> Self | None:
        return self.kids[0] if self.kids else None

    def three(self) -> Self | None:
        found = self.kids[0] if self.kids else None
        return found


print(Tree().one(True) is not None, Tree().two(), Tree().three())
