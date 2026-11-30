# typy-test: TYP-25
# typy-expect: accepted
# `next` of an `Any` value steps the iterator it holds, a generator, or an instance of a class
# with `__next__`, giving each item as an object and sharing its position, with a default
# when it is spent; any other value raises CPython's `TypeError`.
from typing import Any, Iterator


def produce() -> Iterator[int]:
    yield 1
    yield 2


class Counter:
    def __init__(self) -> None:
        self.count = 0

    def __iter__(self) -> "Counter":
        return self

    def __next__(self) -> int:
        self.count += 1
        if self.count > 2:
            raise StopIteration
        return self.count


words: Any = iter(["a", "b"])
print(next(words), next(words), next(words, "end"))
numbers: Any = produce()
print(next(numbers), next(numbers), next(numbers, None))
counted: Any = Counter()
print(next(counted), next(counted), next(counted, 0))
stepper: Any = iter(range(3))
print([next(stepper) for _ in range(2)], list(stepper))
values: list[Any] = [[1], "ab", 5, {1: 2}]
for value in values:
    try:
        print(next(value))
    except TypeError as error:
        print("TypeError", error)
nothing: list[int] = []
done: Any = iter(nothing)
try:
    next(done)
except StopIteration:
    print("StopIteration")
