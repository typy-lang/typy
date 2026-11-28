# typy-test: TYP-36
# typy-expect: rejected E0404 at 15:15
from typing import Self


class Node:
    def __init__(self, parent: Self | None = None) -> None:
        self.parent = parent


class Named(Node):
    pass


child = Named(Node())
