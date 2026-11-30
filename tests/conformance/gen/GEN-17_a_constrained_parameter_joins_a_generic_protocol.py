# typy-test: GEN-17
# typy-expect: accepted
# `S | Named[S]` takes a value of a constraint, an instance of a class that fits the
# protocol, and a parameter declared with the protocol; a value of another member of a
# union leaves `S` to its first constraint where the result does not name it.
from typing import Protocol


class Named[S](Protocol):
    def name(self) -> S: ...


class Item:
    def __init__(self, text: str) -> None:
        self.text = text

    def name(self) -> str:
        return self.text


def value[S: (str, bytes)](given: S | Named[S]) -> S:
    if isinstance(given, (str, bytes)):
        return given
    return given.name()


def size[S: (str, bytes)](given: int | S | Named[S]) -> int:
    if isinstance(given, int):
        return given
    return len(value(given))


def show(given: Named[str]) -> str:
    return value(given).upper()


print(value("a"), value(b"b"), value(Item("c")), show(Item("d")))
print(size(3), size("four"), size(b"xy"), size(Item("seven")))
