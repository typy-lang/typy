# typy-test: LIB-51
# typy-expect: rejected E0201 at 14:12
# `copy.replace` of Python 3.13 calls the `__replace__` a dataclass, a named tuple or a class
# of `datetime` gives, which TyPy gives from 1.0; until then it is refused as planned.
import copy
from dataclasses import dataclass


@dataclass
class Point:
    x: int


print(copy.replace(Point(1), x=2))
