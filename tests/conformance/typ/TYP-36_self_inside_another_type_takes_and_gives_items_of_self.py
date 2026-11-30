# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Tree:
    def __init__(self, name: str) -> None:
        self.name = name
        self.kids: list[Self] = []
        self.index: dict[str, Self] = {}

    def adopt(self, kids: list[Self]) -> Self:
        for kid in kids:
            self.kids.append(kid)
            self.index[kid.name] = kid
        kids.append(self)
        return self

    def first(self) -> Self | None:
        return self.kids[0] if self.kids else None

    def named(self, name: str) -> Self:
        return self.index[name]

    def pairs(self) -> list[tuple[str, Self]]:
        return [(kid.name, kid) for kid in self.kids]

    def deepest(self) -> Self:
        best = self
        for kid in self.kids:
            found = kid.deepest()
            if len(found.name) > len(best.name):
                best = found
        return best


class Labelled(Tree):
    def label(self) -> str:
        return self.name.upper()


given = [Labelled("a"), Labelled("bb")]
root = Labelled("r").adopt(given)
print(len(given), given[-1].label())
first = root.first()
print(first.label() if first is not None else "-")
print(root.named("bb").label(), root.deepest().label())
print([name for name, _ in root.pairs()], len(root.kids))
