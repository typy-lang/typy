# typy-test: TYP-25
# typy-expect: accepted
# `+` of two lists or two tuples, `*` of a sequence and an `int`, the operators of sets and
# `|` of dicts run on `Any` values as their types do, and an augmented operator changes a
# list, a set or a dict in place, so another name for it sees the change. Other operands
# raise CPython's `TypeError`.
from typing import Any

items: Any = [3, 1]
alias = items
other: Any = ["x"]
pair: Any = (1, 2)
print(items + [4], items + other, pair + (3,), [0] + items)
items += (5, 6)
print(items, alias)
count: Any = 2
print(items * count, count * pair, pair * True, [7] * count)
items *= 2
print(alias)
left: Any = {1, 2, 3}
right: Any = {2, 3, 4}
print(left | right, left & right, left - right, left ^ right)
alias_set = left
left |= {9}
left -= {1}
print(alias_set)
first: Any = {"a": 1}
second: Any = {"b": 2}
print(first | second)
alias_dict = first
first |= [("c", 3)]
print(alias_dict)
for attempt in range(5):
    try:
        if attempt == 0:
            print(items + 1)
        elif attempt == 1:
            print(items * 2.5)
        elif attempt == 2:
            print(first + second)
        elif attempt == 3:
            print(left | [1])
        else:
            print(pair - pair)
    except TypeError as error:
        print(error)
