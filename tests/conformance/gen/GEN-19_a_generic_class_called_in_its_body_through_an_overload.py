# typy-test: GEN-19, TYP-35
# typy-expect: accepted
# A call of a generic class in its own body, where its own type is declared, takes the
# overload of `__init__` that fits even when the overload gives none of the class's types.
from typing import Any, overload


class Window[T]:
    @overload
    def __init__(self, *, size: int = 2) -> None: ...
    @overload
    def __init__(self, items: list[T], size: int = 2) -> None: ...
    def __init__(self, items: list[T] | None = None, size: int = 2) -> None:
        self.items: list[T] = []
        if items is not None:
            self.items = items[-size:]
        self.size = size

    def cleared(self) -> "Window[T]":
        made: Window[T] = Window(size=self.size)
        return made

    def pushed(self, item: T) -> "Window[T]":
        return Window(self.items + [item], self.size)


window: Window[int] = Window()
print(window.pushed(1).pushed(2).pushed(3).items, window.pushed(4).cleared().items)
