# typy-test: CLS-50
# typy-expect: accepted
import math
from typing import overload


class Cents:
    def __init__(self, cents: int) -> None:
        self.cents = cents

    def __float__(self) -> float:
        return self.cents / 100

    def __int__(self) -> int:
        return self.cents // 100

    @overload
    def __round__(self, ndigits: None = None) -> int: ...
    @overload
    def __round__(self, ndigits: int) -> "Cents": ...
    def __round__(self, ndigits: int | None = None) -> "int | Cents":
        if ndigits is None:
            return round(self.cents / 100)
        return Cents(round(self.cents, ndigits - 2))

    def __floor__(self) -> int:
        return self.cents // 100

    def __ceil__(self) -> int:
        return -(-self.cents // 100)

    def __trunc__(self) -> int:
        return int(self)

    def __divmod__(self, other: int) -> "tuple[int, Cents]":
        quotient, rest = divmod(self.cents, other)
        return (quotient, Cents(rest))

    def __rdivmod__(self, other: int) -> tuple[int, int]:
        return divmod(other, self.cents)

    def __repr__(self) -> str:
        return f"Cents({self.cents})"


class Plain:
    def __float__(self) -> float:
        return 2.5


money = Cents(1234)
whole: int = round(money)
tenth: Cents = round(money, 1)
print(float(money), int(money), whole, tenth, math.floor(money), math.ceil(money))
print(math.trunc(Cents(-150)), divmod(money, 5), divmod(10000, money))
print(math.floor(Plain()), math.ceil(Plain()), float(Plain()) + 1)
