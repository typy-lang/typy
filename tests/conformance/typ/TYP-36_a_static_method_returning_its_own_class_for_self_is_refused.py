# typy-test: TYP-36
# typy-expect: rejected E0433 at 9:16
from typing import Self


class Shape:
    @staticmethod
    def make() -> Self:
        return Shape()
