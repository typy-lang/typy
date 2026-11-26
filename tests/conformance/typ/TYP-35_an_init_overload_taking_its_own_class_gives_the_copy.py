# typy-test: TYP-35, GEN-19
# typy-expect: accepted
# An overload of `__init__` that takes the class's own type gives the copy of the argument's
# type arguments, and one whose `self` names a copy takes the type parameters it leaves open
# from the other arguments.
from typing import Any, overload


class Pair:
    def __init__(self, key: str, value: float) -> None:
        self.key = key
        self.value = value


def pairs_of(given: Any) -> list[tuple[Any, Any]]:
    if isinstance(given, list):
        return [(pair[0], pair[1]) for pair in given]
    if isinstance(given, Pair):
        return [(given.key, given.value)]
    return [(pair[0], pair[1]) for pair in given.pairs]


class Bag[K, V]:
    @overload
    def __init__(self, other: "Bag[K, V]", /) -> None: ...
    @overload
    def __init__(self: "Bag[str, V]", /, **values: V) -> None: ...
    @overload
    def __init__(self, pairs: list[tuple[K, V]], /) -> None: ...
    @overload
    def __init__(self: "Bag[str, float]", pair: "Pair", /) -> None: ...
    def __init__(self, given: Any = None, /, **values: Any) -> None:
        self.pairs: list[tuple[K, V]] = []
        if given is not None:
            for key, value in pairs_of(given):
                self.put(key, value)
        for name, value in values.items():
            self.put(name, value)

    def put(self, key: Any, value: Any) -> None:
        held_key: K = key
        held_value: V = value
        self.pairs.append((held_key, held_value))


first = Bag([(1, "a")])
again = Bag(first)
named = Bag(x=1.5, y=2.5)
single = Bag(Pair("k", 2.5))
print(again.pairs, named.pairs, type(again) is type(first), single.pairs)
