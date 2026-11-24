# typy-test: TYP-25
# typy-expect: accepted
# An attribute, a method, an operator and an ordering of an `Any` value bind to the type of
# the value when the program runs, as CPython binds them, also through an instance's
# operator methods and with augmented assignment.
from typing import Any


class Money:
    def __init__(self, cents: int) -> None:
        self.cents = cents

    def __add__(self, other: int) -> "Money":
        return Money(self.cents + other)

    def __lt__(self, other: "Money") -> bool:
        return self.cents < other.cents

    def __neg__(self) -> "Money":
        return Money(-self.cents)

    def doubled(self) -> int:
        return self.cents * 2


def text(value: Any) -> None:
    print(value.upper(), value.isspace(), value.startswith("a"), value.split(","))


def numbers(left: Any, right: Any) -> None:
    print(left + right, left * 2, left - 1, -left, left < right, 3 + left, left / 2, left ** 2)


def money(value: Any) -> None:
    print(value.cents, value.doubled(), (value + 1).cents, (-value).cents, value < Money(100))


def total(values: list[Any]) -> int:
    found = 0
    for value in values:
        found += value
    return found


class Tally:
    def __init__(self) -> None:
        self.count = 0
        self.parts = [0, 0]


def tally(values: list[Any]) -> Tally:
    held = Tally()
    for value in values:
        held.count += value
        held.parts[0] += value
    return held


text("a,b")
text(" ")
numbers(3, 4)
numbers(2.5, 1)
numbers(True, 2)
money(Money(5))
print(total([1, 2, True]), tally([1, 2]).count, tally([3]).parts)
