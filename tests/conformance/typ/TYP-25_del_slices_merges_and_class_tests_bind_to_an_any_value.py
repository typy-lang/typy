# typy-test: TYP-25
# typy-expect: accepted
# `del` of an item, a slice assigned, `**` in a dict display, and `isinstance` and
# `issubclass` with classes held as `Any` run as the type of the value does, with CPython's
# errors (TYP-25).
from typing import Any

numbers: Any = [1, 2, 3, 4, 5]
table: Any = {"k": 1, "z": 2}
del numbers[0]
numbers[0:1] = [7, 8]
del numbers[::2]
del table["k"]
print(numbers, table)
typed: dict[str, int] = {"a": 0}
print({**table}, {"x": 1, **table, "z": 9}, {**typed, **table})
merged: dict[str, int] = {**table, "q": 3}
print(merged)
whole: Any = int
kinds: Any = (str, bool)
print(isinstance(3, whole), isinstance("s", kinds), isinstance(True, (whole, str)))
print(issubclass(bool, whole), issubclass(whole, (str, float)))
truth: Any = bool
print(issubclass(truth, int))
try:
    del table["missing"]
except KeyError as error:
    print("KeyError", error)
try:
    print({**numbers})
except TypeError as error:
    print("TypeError", error)
