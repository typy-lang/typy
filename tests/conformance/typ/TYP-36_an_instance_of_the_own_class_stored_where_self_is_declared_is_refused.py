# typy-test: TYP-36
# typy-expect: rejected E0433 at 11:21
from typing import Self


class Node:
    def __init__(self) -> None:
        self.next: Self | None = None

    def wrong(self) -> None:
        self.next = Node()
