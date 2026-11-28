# typy-test: TYP-36
# typy-expect: rejected E0402 at 16:1
from typing import Self


class Node:
    def __init__(self) -> None:
        self.next: Self | None = None


class Named(Node):
    pass


item = Named()
item.next = Node()
