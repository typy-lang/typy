# typy-test: GEN-19
# typy-expect: accepted
from collections.abc import Callable


class Table[K, V]:
    def __init__(self, make: Callable[[], V] | None = None) -> None:
        self.make = make
        self.rows: dict[K, V] = {}

    def row(self, key: K) -> V:
        make = self.make
        if key not in self.rows and make is not None:
            self.rows[key] = make()
        return self.rows[key]


class Pair[A, B]:
    def __init__(self, first: A, second: B) -> None:
        self.first = first
        self.second = second


groups: Table[str, list[int]] = Table(list)
groups.row("a").append(1)
groups.row("a").append(2)
names: Table[int, set[str]] = Table(set)
names.row(1).add("x")
empty: Table[str, float] = Table()
pairs: dict[str, Table[str, dict[str, int]]] = {"a": Table(dict)}
pairs["a"].row("z")["n"] = 3
widened: Pair[float, str | None] = Pair(1.5, None)
print(groups.rows, names.rows, empty.rows, pairs["a"].rows)
print(widened.first + 0.5, widened.second)
widened.second = "b"
print(widened.second)
