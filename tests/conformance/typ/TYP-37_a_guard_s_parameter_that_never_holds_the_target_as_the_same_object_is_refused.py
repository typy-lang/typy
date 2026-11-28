# typy-test: TYP-37
# typy-expect: rejected E0202 at 6:14
from typing import TypeGuard


def all_ints(values: list[object]) -> TypeGuard[list[int]]:
    return all(isinstance(value, int) for value in values)

