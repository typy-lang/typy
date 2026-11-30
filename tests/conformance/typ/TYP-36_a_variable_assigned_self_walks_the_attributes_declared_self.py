# typy-test: TYP-36
# typy-expect: accepted
from dataclasses import dataclass
from typing import Self


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Self | None = None

    def last(self) -> Self:
        node = self
        while node.next is not None:
            node = node.next
        return node

    def push(self, other: Self) -> Self:
        self.last().next = other
        return other

    @property
    def following(self) -> Self | None:
        return self.next


class Named(Node):
    def label(self) -> str:
        return f"n{self.value}"


@dataclass
class Link:
    name: str
    parent: Self | None = None

    def root(self) -> Self:
        found: Self = self
        while found.parent is not None:
            found = found.parent
        return found


class Special(Link):
    def shout(self) -> str:
        return self.name.upper()


first = Named(1)
first.push(Named(2)).push(Named(3))
print(first.last().label())
following = first.following
print(following.label() if following is not None else "-")
top = Special("top")
leaf = Special("leaf", Special("mid", top))
print(leaf.root().shout())
