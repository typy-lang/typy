# typy-test: TYP-37
# typy-expect: accepted
# A guard of a container whose items its value does not bear out raises TypeError, so a
# narrowed read never takes an item of another type; CPython raises it where the item is used.
from typing import TypeGuard


def all_ints(value: object) -> TypeGuard[list[int]]:
    return True


def total(value: object) -> int:
    if all_ints(value):
        return sum(value)
    return 0


words: list[str] = ["a"]
try:
    print(total(words))
except TypeError:
    print("raised TypeError")
print(total([1, 2]))
