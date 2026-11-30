# typy-test: GEN-03
# typy-expect: accepted
# A copy whose types hold a type parameter is checked and never run, and so is a generator
# expression in its methods; the copies a program makes run them.
from collections.abc import Iterable
from typing import Any, overload


class Pairs[T]:
    @overload
    def __init__[A](self: "Pairs[tuple[A, A]]", iterable: Iterable[A]) -> None: ...
    def __init__(self, iterable: Any) -> None:
        self._pool: list[Any] = [item for item in iterable]

    def first_pair(self) -> T:
        made: Any = tuple(self._pool[i] for i in range(2))
        return made


left, right = Pairs([1, 2, 3]).first_pair()
print(left + right, Pairs("ab").first_pair())
