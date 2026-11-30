# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value converts to a container of union items, of fixed tuples or of containers, to
# a fixed tuple, to an optional of one, and to a `Callable`, which calls the value it holds:
# each a new value of the declared type (ADR-0129).
from collections.abc import Callable
from typing import Any

mixed: Any = [1, "x", 2]
values: list[int | str] = mixed
print(values)
pairs: Any = [(1, "a"), (2, "b")]
typed_pairs: list[tuple[int, str]] = pairs
print(typed_pairs)
pair: Any = (1, "x")
fixed: tuple[int, str] = pair
print(fixed)
doubling: Any = lambda n: n * 2
twice: Callable[[int], int] = doubling
print(twice(21))
nested: Any = {"a": [1, 2], "b": [3]}
groups: dict[str, list[int]] = nested
print(groups)
members: Any = {1, "z"}
kinds: set[int | str] = members
print(len(kinds))
nothing: Any = None
maybe: tuple[int, str] | None = nothing
print(maybe)


def total(entries: list[tuple[str, int]]) -> int:
    return sum(count for _, count in entries)


entries: Any = [("a", 1), ("b", 2)]
print(total(entries))
