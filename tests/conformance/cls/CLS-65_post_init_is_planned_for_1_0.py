# typy-test: CLS-65
# typy-expect: rejected E0201 at 12:9
# `__post_init__` of a dataclass is planned for 1.0 with the other special methods no other
# requirement names.
from dataclasses import dataclass


@dataclass
class Point:
    x: int

    def __post_init__(self) -> None:
        print(self.x)
