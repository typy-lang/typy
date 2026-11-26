# typy-test: TYP-35
# typy-expect: accepted
# A decorated implementation takes overloads, which a call of the decorated function reads.
from collections.abc import Callable
from typing import overload


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    def wrapper(*args: P.args, **kwargs: P.kwargs) -> R:
        print("calling")
        return function(*args, **kwargs)

    return wrapper


@overload
def twice(x: int) -> int: ...


@overload
def twice(x: str) -> str: ...


@logged
def twice(x: int | str) -> int | str:
    return x * 2


print(twice(2) + 1, twice("a").upper())
