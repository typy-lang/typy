# typy-test: TYP-25
# typy-expect: accepted
# A view of a dict's items or values held as `Any` gives every entry, also of a dict with a
# deleted entry and one that has grown.
from typing import Any

small: Any = {"a": 2, "b": 1, "c": 1}
print(list(small.items()), list(small.keys()), list(small.values()), list(small))
for key, value in small.items():
    print(key, value)
grown: Any = {str(number): number for number in range(20)}
del grown["3"]
print(len(list(grown.items())), 19 in grown.values(), 3 in grown.values())
print(("4", 4) in grown.items(), ("3", 3) in grown.items())
