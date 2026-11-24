# typy-test: TYP-25
# typy-expect: accepted
# `<` and the other orderings of `Any` values, and `sort`, `sorted`, `min` and `max` of
# items that hold them, compare as the values' types do: numbers by their values, strings
# and lists item by item, and instances through `__lt__`. Values of types that do not order
# raise CPython's `TypeError`.
from typing import Any


class Score:
    def __init__(self, value: int) -> None:
        self.value = value

    def __lt__(self, other: "Score") -> bool:
        return self.value < other.value

    def __repr__(self) -> str:
        return f"Score({self.value})"


def key_of(value: Any) -> Any:
    return value


numbers: list[Any] = [3, 1.5, True, 2]
numbers.sort()
print(numbers, sorted(numbers, reverse=True), min(numbers), max(numbers))
words: list[Any] = ["b", "a", "c"]
print(sorted(words), min(words), max(words, default="z"))
print(sorted(numbers, key=key_of), max(numbers, key=key_of))
scores: list[Any] = [Score(3), Score(1)]
print(sorted(scores), min(scores))
left: Any = [1, 2]
right: Any = [1, 3]
print(left < right, left >= right, (1, "a") < (1, "b"))
first: Any = 3
second: Any = 2.5
print(first < second, first > second, "a" < "b")
pairs: list[tuple[int, Any]] = [(2, "x"), (1, "y")]
print(sorted(pairs))
mixed: list[Any] = [1, "a"]
for attempt in range(5):
    try:
        if attempt == 0:
            mixed.sort()
        elif attempt == 1:
            print(sorted(mixed))
        elif attempt == 2:
            print(min(mixed))
        elif attempt == 3:
            text: Any = "a"
            print(first < text)
        else:
            print(left < first)
    except TypeError as error:
        print(error)
