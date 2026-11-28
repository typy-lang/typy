# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Link:
    parent: Self | None

    def __init__(self) -> None:
        self.parent = None


print(Link().parent)
