# typy-test: GEN-01
# typy-expect: accepted
# A `lambda` or a built-in function given for a `Callable` whose result is a type parameter
# takes its parameters' types from what the other arguments give, and its result gives the
# rest.
from collections.abc import Callable


def mapped[T, R](items: list[T], function: Callable[[T], R]) -> list[R]:
    return [function(item) for item in items]


def paired[K, V](keys: list[K], make: Callable[[K], V]) -> dict[K, V]:
    return {key: make(key) for key in keys}


def scaled(items: list[int], factor: int) -> list[float]:
    return mapped(items, lambda item: item * factor / 2)


lengths = mapped(["a", "bb"], lambda word: len(word))
print(lengths, sum(lengths))
print(mapped([1, 2], lambda number: str(number * 2)))
print(paired([1, 2], make=lambda key: [key] * key))
print(scaled([1, 2], 3))
print(mapped(["a", "bb"], len), mapped(["a"], str.upper), paired([2], make=str))
