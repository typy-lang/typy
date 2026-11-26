# typy-test: TYP-25
# typy-expect: accepted
# `and` and `or` give the operand that decides, so with an `Any` operand they give an `Any`
# value, as CPython does.
from typing import Any


def choose(flag: bool, value: Any) -> str:
    if flag and value:
        return "both"
    return "not both"


held: Any = 3
print(choose(True, 1), choose(True, 0), choose(False, 1))
print(True and held, False or held, held and True, held or "unused")
