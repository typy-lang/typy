# typy-test: TYP-25
# typy-expect: accepted
# Assigning an attribute of an `Any` value assigns it as the value's type has it, through a
# property's setter too, and raises `AttributeError` for a type without the attribute.
from typing import Any


class Box:
    def __init__(self) -> None:
        self.count = 0
        self.label: str | None = None
        self.data: Any = None
        self._size = 1

    @property
    def size(self) -> int:
        return self._size

    @size.setter
    def size(self, value: int) -> None:
        self._size = value * 10


def fill(box: Any) -> None:
    box.count = 3
    box.label = "x"
    box.data = [1, 2]
    box.size = 2
    box.count += 4
    print(box.count, box.label, box.data, box.size)


fill(Box())
for target in [7, None]:
    holder: Any = target
    try:
        holder.count = 1
    except AttributeError as error:
        print(type(error).__name__)
