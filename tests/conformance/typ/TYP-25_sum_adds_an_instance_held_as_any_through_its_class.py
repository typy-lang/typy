# typy-test: TYP-25
# typy-expect: accepted
# `sum` of `Any` values adds an instance through its class's `__add__` and `__radd__`, which
# take the start first, and adds numbers as CPython does, floats with compensated sums
# (TYP-25).
from typing import Any


class Money:
    def __init__(self, cents: int) -> None:
        self.cents = cents

    def __add__(self, other: "Money") -> "Money":
        return Money(self.cents + other.cents)

    def __radd__(self, other: int) -> "Money":
        return Money(self.cents + other)


wallet: list[Any] = [Money(1), Money(2)]
print(sum(wallet).cents, sum(wallet, Money(10)).cents)
held: Any = Money(5)
print((held + held).cents, (0 + held).cents)
tenths: Any = [0.1] * 10
print(sum(tenths), sum([1, 2, 3]))
