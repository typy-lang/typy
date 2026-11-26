# typy-test: TYP-35
# typy-expect: accepted
# An operator and a subscript give the result of the overload of the special method the
# operand fits.
from typing import overload


class Vector:
    def __init__(self, x: float, y: float) -> None:
        self.x = x
        self.y = y

    @overload
    def __mul__(self, other: float) -> "Vector": ...

    @overload
    def __mul__(self, other: "Vector") -> float: ...

    def __mul__(self, other: "float | Vector") -> "Vector | float":
        if isinstance(other, Vector):
            return self.x * other.x + self.y * other.y
        return Vector(self.x * other, self.y * other)

    @overload
    def __getitem__(self, index: int) -> float: ...

    @overload
    def __getitem__(self, index: str) -> str: ...

    def __getitem__(self, index: int | str) -> float | str:
        if isinstance(index, str):
            return index + "!"
        return self.x if index == 0 else self.y


v = Vector(1.0, 2.0)
print((v * 2.0).y, v * v, v[1], v["key"].upper())
