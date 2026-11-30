# typy-test: TYP-36
# typy-expect: accepted
from typing import Self


class Counter:
    def __init__(self) -> None:
        self.count = 0

    def bumped(self) -> Self:
        def step() -> Self:
            self.count += 1
            return self

        return step()


print(Counter().bumped().bumped().count)
