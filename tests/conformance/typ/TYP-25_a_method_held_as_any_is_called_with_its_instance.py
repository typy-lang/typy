# typy-test: TYP-25
# typy-expect: accepted
# A method bound to an instance and a class method held as `Any` are called as CPython calls
# them: the instance, or the class, comes first, and CPython's `TypeError` for a call that does
# not fit counts it as CPython counts it (ADR-0128).
from typing import Any


class Counter:
    def __init__(self) -> None:
        self.total = 0

    def add(self, amount: int, *, times: int = 1) -> int:
        self.total += amount * times
        return self.total

    @classmethod
    def label(cls, prefix: str) -> str:
        return prefix + cls.__name__


counter = Counter()
add: Any = counter.add
print(add(2), add(3, times=2))
named: Any = Counter.label
print(named("<"))
try:
    add()
except TypeError as error:
    print("TypeError", error)
try:
    add(1, 2)
except TypeError as error:
    print("TypeError", error)
print(counter.total)
