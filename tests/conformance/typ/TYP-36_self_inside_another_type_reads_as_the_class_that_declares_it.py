# typy-test: TYP-36
# typy-expect: rejected E0414 at 30:13
from typing import Self


class Tree:
    def __init__(self, name: str) -> None:
        self.name = name
        self.kids: list[Self] = []

    def add(self, kid: Self) -> Self:
        self.kids.append(kid)
        return self

    def leaves(self) -> list[Self]:
        if not self.kids:
            return [self]
        found: list[Self] = []
        for kid in self.kids:
            found.extend(kid.leaves())
        return found


class Labelled(Tree):
    def label(self) -> str:
        return self.name.upper()


root = Labelled("r").add(Labelled("a")).add(Labelled("b"))
print([leaf.label() for leaf in root.leaves()])
