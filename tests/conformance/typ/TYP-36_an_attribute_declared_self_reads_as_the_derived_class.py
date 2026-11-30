# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Self | None = None

    def link(self, other: Self) -> Self:
        self.next = other
        return self


class Named(Node):
    def label(self) -> str:
        return f"n{self.value}"


a = Named(1)
b = Named(2)
a.link(b)
if a.next is not None:
    print(a.next.label())
