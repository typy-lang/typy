# typy-test: TYP-35
# typy-expect: accepted
# A constructor overload solves the class's type parameters with its own, so a `lambda` or
# a built-in function typed by the class's parameter reads the argument that gives it.
from collections.abc import Callable
from typing import Any, overload


class Keep[T]:
    @overload
    def __init__[R](self, predicate: Callable[[T], R], items: list[T]) -> None: ...
    def __init__(self, predicate: Any, items: list[T]) -> None:
        self.items = [item for item in items if predicate(item)]


print(Keep(lambda x: x > 1, [1, 2, 3]).items, Keep(len, ["", "a", "bc"]).items)
