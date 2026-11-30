# typy-test: TYP-23
# typy-expect: accepted
# A default of an `object` or `Any` parameter is an object of its own type, also one an
# override gives and the instance's class chooses.
from typing import Any


def f(x: object = 0) -> object:
    return x


def g(x: Any = 2.5, label: object = None) -> str:
    return f"{x} {label}"


class C:
    def show(self, x: object = "d") -> object:
        return x


class D(C):
    def show(self, x: object = 7) -> object:
        return x


def call(item: C) -> object:
    return item.show()


print(f(), f("a"), g(), g(1, "b"), C().show(), D().show(), call(D()), call(C()))
