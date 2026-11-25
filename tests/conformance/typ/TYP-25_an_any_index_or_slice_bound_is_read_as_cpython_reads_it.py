# typy-test: TYP-25
# typy-expect: accepted
# An index or a slice bound that is an `Any` value is read when the program runs, as CPython
# reads it through `__index__`: an `int`, and a `bool` as 0 or 1, index a list, a tuple, a
# `str`, `bytes`, a bytearray and a range, `None` is a missing slice bound, and any other
# type raises the container's `TypeError`. The slice error is printed by type only, since
# CPython 3.15 reworded it.
from typing import Any

items = [10, 20, 30]
pair: tuple[int, ...] = (1, 2)
word = "abc"
raw = b"xyz"
grown = bytearray(b"pq")
span = range(5)
indices: list[Any] = [1, True, -1, "a", 2.5, None]
for index in indices:
    for name in ["list", "tuple", "str", "bytes", "bytearray", "range", "store"]:
        try:
            if name == "list":
                print(items[index])
            elif name == "tuple":
                print(pair[index])
            elif name == "str":
                print(word[index])
            elif name == "bytes":
                print(raw[index])
            elif name == "bytearray":
                print(grown[index])
            elif name == "range":
                print(span[index])
            else:
                items[index] = 99
                print(items)
        except (TypeError, IndexError) as error:
            print(name, type(error).__name__, error)
bounds: list[Any] = [1, None, True, -2]
for bound in bounds:
    print(items[bound:], word[:bound], pair[::bound if bound else 1], span[bound:])
wrong: Any = "a"
try:
    print(items[wrong:])
except TypeError as error:
    print(type(error).__name__)
