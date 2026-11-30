# typy-test: TYP-36
# typy-expect: accepted
from dataclasses import dataclass
from typing import Self


@dataclass
class Link:
    name: str
    parent: Self | None = None


print(Link("a", Link("b")))
