# typy-test: TYP-25
# typy-expect: accepted
# `sort` with a `key` through an `Any` value computes each item's key once, in order, then
# sorts the list by its keys, stably, as CPython does: a typed key takes each item as its
# parameter's type, `reverse` is read by its truth, a key that raises leaves the list as it
# was, keys that do not order raise CPython's `TypeError`, and a value without `sort` raises
# `AttributeError` before any key is computed.
from typing import Any


def by_length(word: str) -> int:
    return len(word)


def loud(value: Any) -> Any:
    print("key", value)
    return value


def failing(value: Any) -> int:
    if value == 3:
        raise ValueError("no key")
    return value


words: Any = ["ccc", "a", "bb", "dd"]
words.sort(key=by_length)
print(words)
words.sort(key=len, reverse=True)
print(words)
words.sort(key=lambda word: word[-1], reverse=False)
print(words)
numbers: list[int] = [3, 1, 2]
held: Any = numbers
held.sort(key=loud)
print(numbers)
held.sort(key=lambda value: -value)
print(numbers)
flag: Any = 1
held.sort(key=loud, reverse=flag)
print(numbers)
held.sort(key=None)
print(numbers)
try:
    held.sort(key=failing)
except ValueError as error:
    print("ValueError", error, numbers)
pairs: Any = [(2, "b"), (1, "z"), (2, "a")]
pairs.sort(key=lambda pair: pair[0])
print(pairs)
mixed: Any = [1, "a", 2]
try:
    mixed.sort(key=lambda value: value)
except TypeError as error:
    print("TypeError", error, mixed)
row: Any = (3, 1)
try:
    row.sort(key=loud)
except AttributeError as error:
    print("AttributeError", error)
half: Any = 1.5
try:
    held.sort(key=loud, reverse=half)
except TypeError as error:
    print("TypeError", error)
