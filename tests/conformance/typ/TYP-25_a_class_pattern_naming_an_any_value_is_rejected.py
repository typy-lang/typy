# typy-test: TYP-25
# typy-expect: rejected E0404 at 9:10
# A class pattern names a class the program knows; an `Any` value is tested with
# `isinstance` instead.
from typing import Any

kind: Any = int
match 3:
    case kind():
        print("an int")
