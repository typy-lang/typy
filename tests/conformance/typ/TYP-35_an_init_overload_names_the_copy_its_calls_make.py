# typy-test: TYP-35
# typy-expect: accepted
# A call of a class takes the first overload of its `__init__` that takes the arguments, and
# an overload whose `self` names a copy of the generic class makes that copy.
from typing import Any, overload


class Pairs[T]:
    @overload
    def __init__[A](self: "Pairs[tuple[A]]", first: list[A], /) -> None: ...
    @overload
    def __init__[A, B](
        self: "Pairs[tuple[A, B]]", first: list[A], second: list[B], /
    ) -> None: ...
    def __init__(self, *lists: Any) -> None:
        self.count = len(lists)


class Counter[N]:
    @overload
    def __init__(self: "Counter[int]") -> None: ...
    @overload
    def __init__(self, start: N) -> None: ...
    def __init__(self, start: Any = 0) -> None:
        self.start = start


class Plain:
    @overload
    def __init__(self, size: int) -> None: ...
    @overload
    def __init__(self, size: str) -> None: ...
    def __init__(self, size: int | str) -> None:
        self.size = str(size)


one: Pairs[tuple[int]] = Pairs([1])
two: Pairs[tuple[int, str]] = Pairs([1], ["x"])
print(one.count, two.count, type(two).__name__)
print(Counter().start + 1, Counter("a").start.upper(), Plain(3).size + Plain("b").size)
