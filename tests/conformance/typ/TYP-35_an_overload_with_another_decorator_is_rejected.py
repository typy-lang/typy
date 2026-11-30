# typy-test: TYP-35
# typy-expect: rejected E0404 at 14:5
# An overload takes only `@staticmethod` or `@classmethod` beside `@overload`, since another
# decorator would change the signature it says calls take.
from typing import overload


def logged(function: object) -> object:
    return function


@overload
@logged
def twice(x: int) -> int: ...


def twice(x: int) -> int:
    return x * 2
