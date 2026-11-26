# typy-test: GEN-17
# typy-expect: accepted
# A protocol may name itself in its methods' signatures: a class satisfies it when its methods
# take the protocol's values and return them, or instances of a class that satisfies it, as
# a linked structure does.
from typing import Protocol


class Node(Protocol):
    def value(self) -> int: ...

    def following(self) -> "Node | None": ...

    def joined(self, other: "Node") -> "Node": ...


class Cell:
    def __init__(self, held: int, after: "Cell | None") -> None:
        self.held = held
        self.after = after

    def value(self) -> int:
        return self.held

    def following(self) -> "Cell | None":
        return self.after

    def joined(self, other: Node) -> "Cell":
        return Cell(self.held + other.value(), None)


class Leaf:
    def value(self) -> int:
        return 100

    def following(self) -> Node | None:
        return None

    def joined(self, other: Node) -> Node:
        return other


def total(start: Node | None) -> int:
    count = 0
    node: Node | None = start
    while node is not None:
        count += node.value()
        node = node.following()
    return count


chain: Node = Cell(1, Cell(2, Cell(3, None)))
print(total(chain), total(Leaf()), chain.joined(Leaf()).value(), Leaf().joined(chain).value())
