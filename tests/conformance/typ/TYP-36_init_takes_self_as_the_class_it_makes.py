# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Node:
    def __init__(self, value: int, parent: Self | None = None) -> None:
        self.value = value
        self.parent = parent


class Named(Node):
    def label(self) -> str:
        return f"n{self.value}"


top = Named(1)
child = Named(2, top)
print(child.parent.label() if child.parent is not None else "-")
