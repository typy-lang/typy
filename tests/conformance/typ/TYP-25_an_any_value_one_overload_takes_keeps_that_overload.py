# typy-test: TYP-25, TYP-29
# typy-expect: accepted
# An `Any` value that only one overload takes, as the others need other arguments, takes
# that overload; methods are called alike.
import itertools
from collections import deque
from typing import Any, overload


class Shelf:
    def __init__(self) -> None:
        self.items = [1, 2, 3]

    @overload
    def get(self, index: int) -> int: ...
    @overload
    def get(self, index: slice) -> list[int]: ...
    def get(self, index: int | slice) -> int | list[int]:
        if isinstance(index, int):
            return self.items[index]
        return self.items[index]


@overload
def pad(text: str) -> str: ...
@overload
def pad(text: str, width: int) -> str: ...
def pad(text: str, width: int = 2) -> str:
    return text * width


def held(x: Any) -> Any:
    return x


s = Shelf()
i: Any = held(1)
part: Any = held(slice(0, 2))
word: Any = held("ab")
print(s.get(i), s.get(part), s.get(0), s.get(slice(1, 3)), pad(word), pad(word, 3))
print(list(itertools.repeat(word, 2)), deque([held(1), held(2)]))
