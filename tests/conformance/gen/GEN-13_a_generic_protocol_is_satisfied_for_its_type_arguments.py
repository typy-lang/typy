# typy-test: GEN-13
# typy-expect: accepted
# A generic protocol is satisfied by each class whose members fit it for its type
# arguments: a call solves them from the class it is given, and a value, a list item or a
# parameter typed by a copy of the protocol holds any class that satisfies that copy.
from typing import Protocol


class Getter[T](Protocol):
    def get(self) -> T: ...


class Pair[K, V](Protocol):
    key: K

    def value(self) -> V: ...


class Box:
    def __init__(self, value: int) -> None:
        self.value = value

    def get(self) -> int:
        return self.value


class Name:
    def get(self) -> str:
        return "name"


class Entry:
    def __init__(self, key: str, amount: float) -> None:
        self.key = key
        self.amount = amount

    def value(self) -> float:
        return self.amount


def fetch[T](source: Getter[T]) -> T:
    return source.get()


def twice(source: Getter[int]) -> int:
    return source.get() * 2


def describe[K, V](pair: Pair[K, V]) -> tuple[K, V]:
    return (pair.key, pair.value())


getters: list[Getter[int]] = [Box(1), Box(2)]
held: Getter[str] = Name()
print(fetch(Box(3)), fetch(Name()), twice(Box(4)), held.get())
print([getter.get() for getter in getters], describe(Entry("a", 2.5)))
