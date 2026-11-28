# typy-test: TYP-37
# typy-expect: accepted
from typing import TypeGuard


def int_list(value: int | list[int]) -> TypeGuard[list[int]]:
    return not isinstance(value, int)


either: int | list[int] = [3, 4]
if int_list(either):
    print(sum(either))
