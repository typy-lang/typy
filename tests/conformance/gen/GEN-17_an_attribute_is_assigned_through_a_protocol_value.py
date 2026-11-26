# typy-test: GEN-17
# typy-expect: accepted
# An attribute of a protocol is assigned through a protocol value, also by an augmented
# assignment: the attribute of the object's class takes the value.
from typing import Protocol


class Named(Protocol):
    name: str
    count: int


class Thing:
    def __init__(self) -> None:
        self.name = "t"
        self.count = 0


class Other:
    def __init__(self, name: str) -> None:
        self.count = 5
        self.name = name


items: list[Named] = [Thing(), Other("o")]
for item in items:
    item.name = item.name + "!"
    item.count += 1
print([(item.name, item.count) for item in items])
