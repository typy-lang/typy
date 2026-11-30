# typy-test: TYP-25
# typy-expect: accepted
# `sum`, `dict` and `reversed` of `Any` values, and `min` and `max` of several values one of
# which is `Any`, run on the objects as CPython runs them. `sum` adds `int` items as integers
# and `float` items with compensated rounding, joins lists and tuples, and raises CPython's
# errors; a generator it reads gives one item at a time. The cases where CPython 3.12 rounds
# an `int` item differently from 3.14 are left out, and the error of a pair that is not
# iterable is printed by type only, since CPython 3.14 reworded it.
from typing import Any, Iterator


def produce(values: list[Any]) -> Iterator[Any]:
    for value in values:
        print("give", value)
        yield value


def negated(value: Any) -> Any:
    return -value


cases: list[Any] = [
    [1, 2, True],
    [0.1] * 10,
    [0.1, 0.2, 0.3],
    [1e100, 1.0, -1e100],
    [2**64, 1.5, -(2**64)],
    [-0.0],
    [float("inf"), 1.0, -1e308],
    [],
]
for case in cases:
    total = sum(case)
    print(repr(total), type(total).__name__)
nothing: Any = []
lists: Any = [[1], [2]]
tuples: Any = [(1,), (2, 3)]
numbers: Any = [1, 2]
print(sum(nothing, -0.0), sum(lists, []), sum(tuples, ()), sum(numbers, 0.5))
start: Any = True
print(sum([1, 2], start), sum(produce([1, 2.5])))
failures: list[Any] = [[1, "a"], [0.5, "a"], [0.5, 10**400], [[1], (2,)]]
for case in failures:
    try:
        print(sum(case))
    except (TypeError, OverflowError) as error:
        print(type(error).__name__, error)
try:
    print(sum(produce([1, "a", 3])))
except TypeError as error:
    print(type(error).__name__, error)
texts: list[Any] = ["", b"", bytearray()]
for text in texts:
    try:
        print(sum(nothing, text))
    except TypeError as error:
        print(type(error).__name__, error)
sources: list[Any] = [
    [1, 2],
    (1, "a"),
    "ab",
    b"ab",
    bytearray(b"ab"),
    range(3),
    {"a": 1, "b": 2},
    {"a": 1, "b": 2}.keys(),
    {"a": 1, "b": 2}.values(),
    {"a": 1, "b": 2}.items(),
    {1, 2},
    5,
]
for source in sources:
    try:
        print([item for item in reversed(source)])
    except TypeError as error:
        print(type(error).__name__, error)
word: Any = "abc"
for letter in reversed(word):
    print(letter)
pairs: list[Any] = [[(1, 2)], [[3, 4]], {"k": "v"}, ["ab"], [(1, 2, 3)], 5]
for source in pairs:
    try:
        table = dict(source)
        table["added"] = None
        print(table)
    except (TypeError, ValueError) as error:
        print(type(error).__name__, error)
try:
    print(dict(pairs[0] + [1]))
except TypeError as error:
    print(type(error).__name__)
four: Any = 4
half: Any = 2.5
print(min(four, half), max(four, 3), min(four, 4.0), max(four, 4.0), max("a", word))
print(min(four, half, key=negated), max(four, half, 7, key=negated))
try:
    print(min(four, word))
except TypeError as error:
    print(type(error).__name__, error)
