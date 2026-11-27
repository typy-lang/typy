# typy-test: TYP-15
# typy-expect: accepted
# An abstract collection named through `collections.abc`, imported as a dotted module, takes
# the built-in collections it holds.
import collections.abc


def first(values: collections.abc.Sequence[int]) -> int:
    return values[0]


def total(values: collections.abc.Iterable[int]) -> int:
    return sum(values)


print(first([4, 5]), first((6, 7)), total({1, 2}))
