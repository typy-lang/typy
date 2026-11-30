# typy-test: CLS-51
# typy-expect: rejected E0306 at 13:7
# A module variable read at module level before it is assigned is refused, and so is a
# class variable the module assigns after its class.
from typing import ClassVar


class Day:
    first: "ClassVar[Day]"



print(Day.first)
Day.first = Day()
