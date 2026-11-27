# typy-test: TYP-25
# typy-expect: accepted
# A call of `dict` of a dict whose keys are `Any` keeps its value type, with or without
# keywords, which add `str` keys.
from typing import Any


def copied(source: dict[Any, int]) -> dict[Any, int]:
    return dict(source)


def extended(source: dict[Any, int]) -> dict[Any, int]:
    return dict(source, extra=1, more=2)


table: dict[Any, int] = {"a": 2, 3: 4}
print(copied(table), extended(table))
total = sum(extended(table).values())
print(total)
