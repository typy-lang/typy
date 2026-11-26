# typy-test: GEN-17
# typy-expect: rejected E0404 at 17:7
# A class derived from a protocol defines each member whose body is `...`, as PEP 544 type
# checkers read it: CPython makes the instance, whose `area` returns `None` where a `float`
# is declared, so TyPy refuses to make one.
from typing import Protocol


class Shape(Protocol):
    def area(self) -> float: ...


class Square(Shape):
    pass


print(Square())
