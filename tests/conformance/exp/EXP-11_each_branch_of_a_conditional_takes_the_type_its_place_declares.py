# typy-test: EXP-11
# typy-expect: accepted
from collections.abc import Iterable


def gather(values: Iterable[int] | None, flag: bool) -> None:
    items: list[int] = [] if values is None else list(values)
    table: dict[str, int] = {} if flag else {"a": 1}
    maybe: list[str] | None = None if flag else []
    print(items, table, maybe)


class Box[T]:
    def __init__(self, items: Iterable[T] | None = None) -> None:
        self.items: list[T] = [] if items is None else list(items)


gather(None, True)
gather([1, 2], False)
print(Box([3]).items, Box[int]().items)
