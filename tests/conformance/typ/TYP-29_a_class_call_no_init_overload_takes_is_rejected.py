# typy-test: TYP-29
# typy-expect: rejected E0432 at 17:7
# A call of a class is checked against the overloads of its `__init__`, not the
# implementation.
from typing import overload


class Plain:
    @overload
    def __init__(self, size: int) -> None: ...
    @overload
    def __init__(self, size: str) -> None: ...
    def __init__(self, size: int | str | float) -> None:
        self.size = size


print(Plain(2.5).size)
