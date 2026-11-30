# typy-test: LIB-02
# typy-expect: accepted
# `any` and `all` read a generator one item at a time and stop at the first item that decides:
# the items after it are never made, an endless generator ends, and the generator is closed.
import itertools
from collections.abc import Iterator

read: list[int] = []


def numbers(values: list[int]) -> Iterator[int]:
    try:
        for value in values:
            read.append(value)
            yield value
    finally:
        print("closed after", read)


print(any(n > 5 for n in itertools.count()))
print(all(n < 3 for n in itertools.count()))
print(any(n > 2 for n in numbers([1, 3, 5])), read)
read.clear()
print(all(n < 3 for n in numbers([1, 3, 5])), read)
read.clear()
print(any(n > 9 for n in numbers([1, 3])), all(n > 0 for n in numbers([])))
print(any(x for x in [0, 0, 7]), all(x for x in range(1, 4)), any(x for x in range(0)))
print(any(x > 1 for x in {1: "a", 2: "b"}), all(c.isupper() for c in "ABc"))
print(any(numbers([0, 2])), all(numbers([1, 0, 4])), read)
