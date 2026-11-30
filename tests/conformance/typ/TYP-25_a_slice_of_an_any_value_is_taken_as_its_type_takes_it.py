# typy-test: TYP-25
# typy-expect: accepted
# A slice of an `Any` value is taken as its type takes it: a list, a tuple, a `str`, `bytes`,
# a bytearray and a range give a value of their own type, a dict looks the slice up as a
# key, and other values raise CPython's `TypeError`. `set()`, `list()` and `dict()` where
# `Any` is expected hold items of any type. The bound error is printed by type only, since
# CPython 3.15 reworded it.
from typing import Any

containers: list[Any] = [[1, 2, 3, 4], (5, 6, 7), "abcd", b"wxyz", bytearray(b"pq"), range(10)]
for container in containers:
    print(container[1:], container[:-1], container[::2], container[None:True])
step: Any = -1
low: Any = 1
print(containers[2][::step], containers[0][low:], containers[5][low::3])
wrongs: list[Any] = [{1, 2}, {"a": 1}, 5]
for wrong in wrongs:
    try:
        print(wrong[1:])
    except (TypeError, KeyError) as error:
        print(type(error).__name__, error)
bad: Any = "x"
try:
    print(containers[0][bad:])
except TypeError as error:
    print(type(error).__name__)
members: Any = set()
members.add(3)
items: Any = list()
items.append("a")
table: Any = dict()
table["k"] = 1.5
print(members, items, table)
