# typy-test: CLS-48
# typy-expect: accepted
# An instance of a class derived from `dict` is a dict, held where the dict is declared, with
# the dict's methods, its own `__missing__` and methods, through a reference of either type and
# through `Any`; `d[key]` and `d[key] += 1` call `__missing__`, and an empty one is false.
from collections.abc import Mapping
from typing import Any


class Tally(dict[str, int]):
    def __init__(self, start: int) -> None:
        super().__init__()
        self.start = start

    def __missing__(self, key: str) -> int:
        return self.start

    def total(self) -> int:
        return sum(self.values()) + self.start


class Groups(dict[str, list[int]]):
    def __missing__(self, key: str) -> list[int]:
        made: list[int] = []
        self[key] = made
        return made


class Counts[T](dict[T, int]):
    def __missing__(self, key: T) -> int:
        return 0

    def add(self, key: T) -> None:
        self[key] = self[key] + 1


class Words(Counts[str]):
    def most(self) -> str:
        return max(self, key=lambda word: self[word])


class Prefixed(dict[str, int]):
    def __init__(self, prefix: str, items: dict[str, int]) -> None:
        super().__init__(items)
        self.prefix = prefix


def size(counts: dict[str, int], view: Mapping[str, int]) -> int:
    return len(counts) + len(view)


def collect(index: dict[str, list[int]], pairs: list[tuple[str, int]]) -> None:
    for key, value in pairs:
        index[key].append(value)


tally = Tally(10)
tally["a"] = 2
print(tally, tally.total(), size(tally, tally), isinstance(tally, dict), isinstance(tally, Mapping))
print(tally["zz"], "zz" in tally, repr(tally), str(tally), [tally], type(tally).__name__)
groups = Groups()
collect(groups, [("a", 1), ("b", 2), ("a", 3)])
print(groups, len(groups))
words = Words()
for word in "a b a c a".split():
    words.add(word)
print(words, words.most(), words["zz"], isinstance(words, Counts))
held: dict[str, int] = words
if isinstance(held, Words):
    print(held.most())
prefixed = Prefixed("p", {"a": 1})
print(prefixed, prefixed.prefix, prefixed == {"a": 1})
dynamic: Any = tally
print(dynamic["a"], len(dynamic), type(dynamic).__name__, dynamic.total(), dynamic["none"])
tally["b"] += 5
held_tally: dict[str, int] = tally
held_tally["c"] += 1
empty = Groups()
print(tally, "empty" if not empty else "full", bool(tally), "yes" if tally else "no")
