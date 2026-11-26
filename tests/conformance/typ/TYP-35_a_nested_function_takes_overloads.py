# typy-test: TYP-35
# typy-expect: accepted
# A function defined inside a function takes overloads, read where it is, also with a
# decorated or generic implementation and in a call that unpacks.
from collections.abc import Callable
from typing import overload


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    return function


def outer(flag: bool) -> str:
    @overload
    def pick(value: int) -> int: ...

    @overload
    def pick(value: str) -> str: ...

    def pick(value: int | str) -> int | str:
        return value

    @overload
    def twice(value: int) -> int: ...

    @overload
    def twice(value: str) -> str: ...

    @logged
    def twice(value: int | str) -> int | str:
        return value * 2

    @overload
    def first[T](items: list[T], key: None = None) -> T: ...

    @overload
    def first[T, K](items: list[T], key: Callable[[T], K]) -> T: ...

    def first[T, K](items: list[T], key: Callable[[T], K] | None = None) -> T:
        if key is None:
            return min(items)
        return min(items, key=key)

    given = (3,)
    picked = str(pick(1) + 1) + pick("a").upper()
    doubled = str(twice(*given) + 1) + twice("b").upper()
    return picked + doubled + str(first([5, 4]) + 1) + first(["bb", "c"], key=len).upper()


print(outer(True))
