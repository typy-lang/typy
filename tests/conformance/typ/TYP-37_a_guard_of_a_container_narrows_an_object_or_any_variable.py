# typy-test: TYP-37
# typy-expect: accepted
from typing import Any, TypeGuard


def int_list(value: object) -> TypeGuard[list[int]]:
    return isinstance(value, list) and all(isinstance(item, int) for item in value)


def word_map(value: Any) -> TypeGuard[dict[str, str]]:
    return isinstance(value, dict)


held: object = [1, 2, 3]
if int_list(held):
    held.append(4)
    print(sum(held), held)
parts: list[object] = [1, "a"]
mixed: object = parts
numbers: object = [5, 6]
print(int_list(numbers))
print(int_list(mixed))
names: Any = {"a": "x"}
if word_map(names):
    print(names["a"].upper())
