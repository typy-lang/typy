# typy-test: TYP-25
# typy-expect: accepted
# A tuple looked for through an `Any` value among the tuples a typed set or dict holds is
# found by its items, as CPython compares tuples: `(1, 2.0)` and `(True, 2)` equal `(1, 2)`,
# and a tuple of another length equals none. `in`, a dict's keys and items, and
# the set methods that look for items all find it.
from typing import Any

seen: set[tuple[int, int]] = {(1, 2), (3, 4)}
table: dict[tuple[int, str], int] = {(1, "a"): 10}
view: Any = seen
lookup: Any = table
print((1, 2) in view, (1, 2.0) in view, (True, 2) in view, (1, 3) in view)
print((1,) in view, (1, "2") in view)
print(lookup[(1, "a")], (1, "a") in lookup, (1, "b") in lookup)
print((1, "a") in lookup.keys(), ((1, "a"), 10) in lookup.items())
try:
    print(lookup[(2, "a")])
except KeyError as error:
    print("KeyError", error)
view.discard((1, 2.0))
print(sorted(seen))
print(sorted(view.difference([(3, 4)])), view.issubset([(3, 4.0)]))
nested: set[tuple[tuple[int, int], str]] = {((1, 2), "a")}
held: Any = nested
print(((1, 2), "a") in held, ((1, 2), "b") in held, ((1, 5), "a") in held)
