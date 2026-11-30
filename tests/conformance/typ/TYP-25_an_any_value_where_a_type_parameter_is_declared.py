# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value passes where a type parameter is declared, and each copy converts it to its
# own type, as an `Any` value converts where that type is declared.
from typing import Any, overload


class Rows[T]:
    @overload
    def __init__[A](self: "Rows[tuple[A]]", first: list[A], /) -> None: ...
    @overload
    def __init__[A, B](
        self: "Rows[tuple[A, B]]", first: list[A], second: list[B], /
    ) -> None: ...
    def __init__(self, *lists: Any) -> None:
        sources: list[list[Any]] = [list(each) for each in lists]
        count = min(len(source) for source in sources)
        self._rows: list[Any] = [tuple(source[i] for source in sources) for i in range(count)]

    def __iter__(self) -> "Rows[T]":
        return self

    def __next__(self) -> T:
        if not self._rows:
            raise StopIteration
        return self._rows.pop(0)


class Counter[N]:
    @overload
    def __init__(self: "Counter[int]") -> None: ...
    @overload
    def __init__(self, start: N, step: N) -> None: ...
    @overload
    def __init__[A, B](self: "Counter[A | B]", start: A, step: B) -> None: ...
    def __init__(self, start: Any = 0, step: Any = 1) -> None:
        self._next: Any = start
        self._step: Any = step

    def __iter__(self) -> "Counter[N]":
        return self

    def __next__(self) -> N:
        value = self._next
        self._next = self._next + self._step
        return value


def pick[T](values: list[Any], like: T) -> T:
    held: T = values[0]
    return held


for a, b in Rows([1, 2], ["x", "y"]):
    print(a + 1, b.upper())
c = Counter()
d = Counter(1, 0.5)
print(next(c) + 1, next(c), next(d), next(d), next(d))
print(pick([5], 0) + 1, pick(["a"], "").upper(), tuple(x for x in pick([[1, 2]], [0])))
