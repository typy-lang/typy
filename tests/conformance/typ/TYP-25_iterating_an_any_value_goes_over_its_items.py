# typy-test: TYP-25
# typy-expect: accepted
# A `for` loop, a comprehension, `yield from`, unpacking and the built-ins that take an
# iterable go over an `Any` value as its type does: the items of a built-in collection, the
# keys of a dict, the values a generator yields, and the items of an instance whose class
# defines `__iter__`. Any other value raises CPython's `TypeError`.
from collections.abc import Iterator
from typing import Any


class Countdown:
    def __init__(self, start: int) -> None:
        self.current = start

    def __iter__(self) -> "Countdown":
        return self

    def __next__(self) -> int:
        if self.current == 0:
            raise StopIteration
        self.current -= 1
        return self.current


def squares(limit: int) -> Iterator[int]:
    for value in range(limit):
        yield value * value


def walk(data: Any) -> list[Any]:
    found: list[Any] = []
    for item in data:
        found.append(item)
    return found


def delegate(data: Any) -> Iterator[Any]:
    yield from data


sources: list[Any] = [
    [1, 2],
    (3, "x"),
    "ab",
    {"k": 1},
    {7},
    range(3),
    b"hi",
    bytearray(b"yo"),
    squares(3),
    Countdown(2),
]
for source in sources:
    print(walk(source))
table: Any = {"a": 1, "b": 2}
print([key for key in table], list(table), list(enumerate(table)))
print(list(zip(table, [1, 2])), list(delegate([4, 5])))
plain = {"a": 1, "b": 2}
print(walk(plain.keys()), walk(plain.values()), walk(plain.items()))
first, second = table
print(first, second)
for key, value in walk([(1, 2), (3, 4)]):
    print(key, value)
left, right = walk([7, 8])
print(left, right)
head, *rest = walk([1, 2, 3])
print(head, rest)
wrongs: list[Any] = [5, 2.5, None]
for wrong in wrongs:
    try:
        print(walk(wrong))
    except TypeError as error:
        print(error)
try:
    one, two = walk([1, 2, 3])
except ValueError as error:
    print(type(error).__name__)
