# typy-test: CLS-25
# typy-expect: accepted
# A class variable a subclass's body gives again is the subclass's own: a method of the base
# reads it through self, and a class derived from the subclass inherits the subclass's value.
from string import Template
from typing import ClassVar


class Shape:
    sides: ClassVar[int] = 0
    name: ClassVar[str] = "shape"
    limit: ClassVar[int | None] = None

    def describe(self) -> str:
        return f"{self.name} with {self.sides} sides, at most {self.limit}"


class Triangle(Shape):
    sides = 3
    name = "triangle"


class Right(Triangle):
    name = "right triangle"


class Square(Shape):
    sides = 4
    limit = 9


class Percent(Template):
    delimiter = "%"


for shape in [Shape(), Triangle(), Right(), Square()]:
    print(shape.describe(), shape.sides)
print(Right.sides, Square.name, Percent("%a costs $5").substitute(a="tea"))
