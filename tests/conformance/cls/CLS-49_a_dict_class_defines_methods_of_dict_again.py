# typy-test: CLS-49
# typy-expect: accepted
# A class derived from `dict` defines the dict's methods and operators again, and typed code
# reaches them through the class, through `Any` and through `object`; an iterable of its keys
# reads the dict's items.
from collections.abc import Iterable
from typing import Any


class Tally(dict[str, int]):
    def __missing__(self, key: str) -> int:
        return 0

    def update(self, words: Iterable[str]) -> None:
        for word in words:
            self[word] += 1

    def copy(self) -> "Tally":
        made = Tally()
        for key, value in self.items():
            made[key] = value
        return made

    def __delitem__(self, key: str) -> None:
        if key in self:
            self.pop(key)

    def __or__(self, other: "Tally") -> "Tally":
        made = self.copy()
        for key, value in other.items():
            made[key] = max(made[key], value)
        return made

    def __ior__(self, other: "Tally") -> "Tally":
        for key, value in other.items():
            self[key] = max(self[key], value)
        return self

    def __repr__(self) -> str:
        return f"Tally({sorted(self.items())})"

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Tally):
            return False
        return sorted(self.items()) == sorted(other.items())

    def __ne__(self, other: object) -> bool:
        return not self == other


class Ranked(Tally):
    def top(self) -> str:
        return max(self, key=lambda word: self[word])


def words_of(keys: Iterable[str]) -> str:
    return " ".join(sorted(keys))


tally = Tally()
tally.update("a b a c".split())
del tally["zz"]
del tally["c"]
other = Tally()
other.update(["b", "b", "d"])
print(tally, tally | other, tally.copy() == tally, tally == other, tally != other)
tally |= other
print(tally, words_of(tally), len(tally), "a" in tally, dict(tally) == {"a": 2, "b": 2, "d": 1})
ranked = Ranked()
ranked.update(["x", "y", "y"])
print(ranked, ranked.top(), ranked.copy(), str(ranked), [ranked], f"{ranked}")
dynamic: Any = ranked
dynamic.update(["x"])
seen: object = tally
print(dynamic, dynamic.top(), seen, repr(seen), dynamic == ranked)
