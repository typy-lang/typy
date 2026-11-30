# typy-test: GEN-17
# typy-expect: accepted
# A built-in value satisfies a protocol of special methods through their operators and
# built-in functions, `__add__` through `+` and `__getitem__` through `[]`, and one of
# properties through its attributes, as `range` has `start`.
from typing import Any, Protocol


class Addable(Protocol):
    def __add__(self, other: int) -> int: ...


class Ordered(Protocol):
    def __lt__(self, other: Any) -> bool: ...


class Negatable(Protocol):
    def __neg__(self) -> int: ...


class Holder(Protocol):
    def __contains__(self, item: str) -> bool: ...

    def __getitem__(self, index: int) -> str: ...


class Bounded(Protocol):
    @property
    def start(self) -> int: ...


def first(holder: Holder) -> str:
    if "a" in holder:
        return holder[0]
    return ""


def begin(bounded: Bounded) -> int:
    return bounded.start


addable: list[Addable] = [2, 5]
ordered: list[Ordered] = [1, 7]
negatable: list[Negatable] = [5, -3]
held: list[Holder] = ["abc", "bcd"]
print([each + 1 for each in addable], [each < 3 for each in ordered])
print([-each for each in negatable], [each[1] for each in held], ["a" in each for each in held])
print(first("abc"), first(["a", "b"]), begin(range(2, 5)))
