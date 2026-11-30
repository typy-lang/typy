# typy-test: TYP-35
# typy-expect: accepted
# A method with type parameters of its own takes overloads.
from typing import overload


class Store:
    @overload
    def get[T](self, items: list[T]) -> T: ...

    @overload
    def get(self, items: str) -> str: ...

    def get[T](self, items: list[T] | str) -> T | str:
        return items[0]


s = Store()
print(s.get([1, 2]) + 1, s.get(["a"]).upper(), s.get("xyz").upper())
