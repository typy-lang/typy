# typy-test: CLS-51
# typy-expect: accepted
# A class variable declared in the class body without a value is assigned at module level
# after the class, as CPython's `datetime` assigns `date.min`; a read before that raises
# CPython's `AttributeError`.
from typing import ClassVar


class Day:
    first: "ClassVar[Day]"
    last: "ClassVar[Day]"
    length: ClassVar[int]

    def __init__(self, number: int) -> None:
        self.number = number

    def is_first(self) -> bool:
        return self.number == Day.first.number

    def __repr__(self) -> str:
        return f"Day({self.number})"


class Workday(Day):
    pass


def first_number() -> int:
    return Day.first.number


try:
    print(first_number())
except AttributeError as error:
    print(error)
Day.first = Day(1)
Day.last = Day(31)
Day.length = 24
print(Day.first, Day.last, Day.length, first_number(), Day(1).is_first(), Day(5).first)
print(Workday.first, Workday(2).last, Workday.length)
