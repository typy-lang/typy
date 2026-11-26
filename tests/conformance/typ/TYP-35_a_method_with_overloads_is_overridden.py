# typy-test: TYP-35
# typy-expect: accepted
# A derived class overrides a method with overloads, and a call through the base reads the
# overload the arguments fit.
from typing import overload


class Base:
    @overload
    def scale(self, value: int) -> int: ...

    @overload
    def scale(self, value: str) -> str: ...

    def scale(self, value: int | str) -> int | str:
        return value


class Twice(Base):
    def scale(self, value: int | str) -> int | str:
        return value * 2


def use(base: Base) -> None:
    print(base.scale(3) + 1, base.scale("a").upper())


use(Base())
use(Twice())
