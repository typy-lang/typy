# typy-test: TYP-35
# typy-expect: accepted
# An overload with type parameters takes the types the arguments give them, and a generic
# implementation runs as the copy for the types the overload gives its own.
from typing import overload


@overload
def first[T](items: list[T]) -> T: ...


@overload
def first(items: str) -> str: ...


def first[T](items: list[T] | str) -> T | str:
    return items[0]


print(first([1, 2]) + 1, first(["a"]).upper(), first("xyz").upper())
