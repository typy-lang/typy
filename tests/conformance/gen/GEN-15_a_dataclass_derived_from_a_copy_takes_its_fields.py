# typy-test: GEN-15
# typy-expect: accepted
# A dataclass derived from a copy of a generic dataclass takes its fields with the copy's
# arguments in their types, before its own, and its methods: `__init__`, `__repr__`, `__eq__`,
# `__hash__` of a frozen class and the order of `order=True`.
from dataclasses import dataclass


@dataclass
class Pair[K, V]:
    key: K
    value: V


@dataclass(frozen=True)
class Point[T]:
    x: T
    y: T


@dataclass
class Named(Pair[str, int]):
    note: str = "none"


@dataclass(frozen=True)
class Located(Point[float]):
    label: str


@dataclass(order=True)
class Ranked(Pair[int, list[str]]):
    pass


named = Named("a", 1)
print(named, named == Named("a", 1), named != Named("b", 1), Named("c", 2, "x").note)
located = Located(1.5, 2.5, "here")
print(located, hash(located) == hash(Located(1.5, 2.5, "here")), located.x + located.y)
print(Ranked(1, ["a"]) < Ranked(2, []), sorted([Ranked(3, []), Ranked(1, ["z"])]))
