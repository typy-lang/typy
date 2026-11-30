# typy-test: TYP-34
# typy-expect: accepted
# A class has one base, so an instance of one class is never one of a class it is not
# related to; an overload's body is checked for each overload with that branch left out.
from typing import overload


class Meters:
    def __init__(self, value: int) -> None:
        self.value = value


class Feet:
    def __init__(self, value: int) -> None:
        self.value = value

    @overload
    def plus(self, other: Meters) -> Meters: ...
    @overload
    def plus(self, other: "Feet") -> "Feet": ...
    def plus(self, other: "Meters | Feet") -> "Meters | Feet":
        if isinstance(other, Meters):
            return Meters(other.value + self.value * 3 // 10)
        return Feet(other.value + self.value)


def describe(value: Meters) -> str:
    if isinstance(value, Feet):
        return value.missing()
    return f"{value.value} m"


print(Feet(10).plus(Meters(2)).value, Feet(10).plus(Feet(5)).value, describe(Meters(4)))
