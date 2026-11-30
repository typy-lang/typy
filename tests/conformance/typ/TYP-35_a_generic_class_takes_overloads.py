# typy-test: TYP-35
# typy-expect: accepted
# A method of a generic class takes overloads that name the class's type parameter, each
# copy reading them with its type argument.
from typing import overload


class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    @overload
    def get(self, index: int) -> T: ...

    @overload
    def get(self, index: str) -> str: ...

    def get(self, index: int | str) -> T | str:
        if isinstance(index, str):
            return index
        return self.item


print(Box(1).get(0) + 1, Box("a").get(0).upper(), Box(2.5).get("k").upper())
