# typy-test: TYP-25
# typy-expect: accepted
# Lists, tuples, sets and dicts whose declared item types differ by `Any` compare and order
# item by item, as CPython compares them: the first items that are not equal decide an
# ordering, and two that do not order raise CPython's `TypeError`. Two `Any` values that hold
# lists of different item types order alike.
from typing import Any

loose: list[Any] = [1, 2.0, "a"]
numbers: list[int] = [1, 2]
print(loose == numbers, numbers == loose, loose != numbers)
print(loose < numbers, numbers <= loose, loose > numbers)
mixed: list[Any] = [1, "a"]
try:
    print(mixed < numbers)
except TypeError as error:
    print("TypeError", error)
same: list[Any] = [1, 2]
print(same == numbers, same <= numbers, numbers >= same)
row: tuple[Any, ...] = (1, 2)
ints: tuple[int, ...] = (1, 3)
print(row < ints, row == ints, ints > row)
s1: set[Any] = {1, 2}
s2: set[int] = {1, 2, 3}
s3: set[Any] = {1.0, 2, 3}
print(s1 == s2, s1 < s2, s1 <= s2, s2 > s1, s2 == s3)
d1: dict[str, Any] = {"a": 1}
d2: dict[str, int] = {"a": 1}
print(d1 == d2, d2 != d1)
nested: list[list[Any]] = [[1, 2]]
nested2: list[list[int]] = [[1, 3]]
print(nested < nested2, nested == nested2, nested2 > nested)


def less(left: Any, right: Any) -> None:
    try:
        print(left < right, left >= right)
    except TypeError as error:
        print("TypeError", error)


less(loose, numbers)
less([1, 2.5], numbers)
less(numbers, [1, "b"])
