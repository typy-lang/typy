# typy-test: GEN-14
# typy-expect: accepted
# A value of type `object`, a class derived from a copy, a class pattern and the comparison
# methods of a generic dataclass derived from a dataclass reach the members of the copy the
# object is of, as CPython reaches the class's.
from dataclasses import dataclass


class Base:
    pass


class Box[T](Base):
    def __init__(self, item: T, count: int) -> None:
        self.item = item
        self.count = count

    def label(self) -> str:
        return "box of " + str(self.item)


class IntBox(Box[int]):
    def label(self) -> str:
        return "int box " + str(self.item + 1)


def look(value: object) -> str:
    if isinstance(value, Box):
        value.item = value.item
        return value.label() + " " + str(value.count * 2)
    return "other"


def matched(value: Base) -> str:
    match value:
        case Box(count=3):
            return "three"
        case Box():
            return "box " + str(value.count)
        case _:
            return "base"


@dataclass
class Point:
    x: int


@dataclass
class Tagged[T](Point):
    tag: T


print(look(Box("a", 1)), look(IntBox(5, 2)), look(3))
print(matched(Box(1, 3)), matched(Box(2.5, 4)), matched(Base()))
print(Tagged(1, "a") == Tagged(1, "a"), Tagged(1, "a") == Tagged(2, "a"), Tagged(1, 2) == Point(1))
