# typy-test: TYP-24
# typy-expect: accepted
# A cast of the result of a call through a function value is tested as any cast is.
from collections.abc import Callable
from typing import cast


def f(x: int | str) -> int | str:
    return x


g: Callable[[int | str], int | str] = f
print(cast(int, g(2)) + 1)
