# typy-test: TYP-25
# typy-expect: accepted
# A method of a collection held as `Any` takes arguments unpacked with `*` and `**`, and a
# `key` held as `Any` orders `sorted`, `min`, `max` and `list.sort` as CPython orders them
# (TYP-25).
from typing import Any

numbers: Any = [3, 1, 2]
more = [5, 6]
numbers.extend(*[more])
numbers.insert(*[0, 9])
print(numbers)
table: Any = {}
options = {"a": 1}
table.update(**options)
print(table)
try:
    numbers.sort(1, key=lambda n: -n)
except TypeError as error:
    print("TypeError", error)
numbers.sort(key=lambda n: -n, reverse=False)
print(numbers)
second: Any = lambda word: word[1]
words = ["ab", "ca", "bb"]
print(sorted(words, key=second), min(words, key=second), max(words, key=second))
words.sort(key=second)
print(words)
size: Any = abs
print(sorted([-3, 1, -2], key=size))
