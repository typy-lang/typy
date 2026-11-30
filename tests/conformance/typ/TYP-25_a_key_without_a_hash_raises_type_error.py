# typy-test: TYP-25
# typy-expect: accepted
# A key of a dict or a member of a set looked for or stored through `Any` is hashed as
# CPython hashes it: numbers, strings, `None`, tuples of them, ranges, classes and instances
# are keys, and a list, a dict, a set, a bytearray or a tuple that holds one raises
# `TypeError`. The message is printed by type only, since CPython 3.14 reworded it.
from typing import Any


class Plain:
    pass


plain = Plain()
keys: list[Any] = [1, 2.5, True, None, "s", b"b", (1, "x"), range(3), plain, int]
table: Any = {}
members: Any = {"seed"}
for key in keys:
    table[key] = 1
    print(key in table, key in members)
print(len(table), table[2.5], 1.0 in table)
bad_keys: list[Any] = [[1], {1: 2}, {3}, (1, [2]), bytearray(b"x")]
for bad in bad_keys:
    for action in range(4):
        try:
            if action == 0:
                print(bad in table)
            elif action == 1:
                print(bad in members)
            elif action == 2:
                print(table[bad])
            else:
                table[bad] = 2
        except TypeError as error:
            print(action, type(error).__name__)
views: Any = table.keys() if False else {1: 2}
try:
    print([1] in views)
except TypeError as error:
    print(type(error).__name__)
