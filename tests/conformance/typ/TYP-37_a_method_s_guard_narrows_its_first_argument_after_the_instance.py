# typy-test: TYP-37
# typy-python: 3.13
# typy-expect: accepted
from typing import TypeGuard, TypeIs


class Checker:
    def __init__(self, limit: int) -> None:
        self.limit = limit

    def is_small(self, value: object) -> TypeGuard[int]:
        return isinstance(value, int) and value < self.limit

    @staticmethod
    def is_text(value: object) -> TypeIs[str]:
        return isinstance(value, str)

    @classmethod
    def is_flag(cls, value: int | bool) -> TypeIs[bool]:
        return isinstance(value, bool)


checker = Checker(10)
items: list[object] = [3, 30, "x", 2.5]
for item in items:
    if checker.is_small(item):
        print("small", item + 1)
    elif Checker.is_text(item):
        print("text", item.upper())
    else:
        print("other", item)
given: int | bool = True
if Checker.is_flag(given):
    print("flag", not given)
else:
    print("number", given + 1)
