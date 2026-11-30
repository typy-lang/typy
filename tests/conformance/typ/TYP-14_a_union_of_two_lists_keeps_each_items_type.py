# typy-test: TYP-14
# typy-expect: accepted
# A union whose members are objects of one class, such as `list[float] | list[int]`, knows
# which member it holds, so each item is read as its own type.
from collections.abc import Sequence

ints = [10, 1]
floats = [2.5, 0.5]
either: list[float] | list[int] = ints
print(repr(either[0]), either, isinstance(either, list))
either = floats
print(repr(either[0]), either, len(either))


def first(values: Sequence[float] | Sequence[int]) -> str:
    return repr(values[0])


def total(values: Sequence[float] | Sequence[int]) -> float:
    result = 0.0
    for index in range(len(values)):
        item = values[index]
        result += item
    return result


print(first(ints), first(floats), first(range(5, 9)), total(ints), total(floats))
