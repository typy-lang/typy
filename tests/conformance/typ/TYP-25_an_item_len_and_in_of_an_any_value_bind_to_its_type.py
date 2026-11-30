# typy-test: TYP-25
# typy-expect: accepted
# An item, an item assignment, `len` and `in` of an `Any` value bind to the type of the
# value: a class's operator method, or a built-in collection by the items it holds, with
# CPython's errors for any other value.
from typing import Any


class Grid:
    def __init__(self) -> None:
        self.cells = [0, 0, 0]

    def __getitem__(self, index: int) -> int:
        return self.cells[index]

    def __setitem__(self, index: int, value: int) -> None:
        self.cells[index] = value

    def __len__(self) -> int:
        return len(self.cells)

    def __contains__(self, value: int) -> bool:
        return value in self.cells


def read_any(value: Any) -> Any:
    return value


def read(data: Any) -> None:
    print(data[0], data[-1], len(data), 1 in data, 9 not in data)


def write(data: Any, key: Any, value: Any) -> None:
    data[key] = value
    print(data)


numbers = [1, 2, 3]
read(numbers)
read((1, 5.5, "x"))
read(range(1, 4))
table: dict[Any, Any] = {0: "zero", -1: "last", 1: "one"}
read(table)
write(numbers, 0, 10)
write(table, "k", [1])
open_items: list[Any] = [None, "a"]
write(open_items, 0, 2.5)
grid = Grid()
grid[1] = 7
read(grid)
holder: Any = grid
holder[2] = 9
print(grid.cells, 7 in holder, len(holder))
value: Any = 2
print(value in [1, 2], value in {2: "two"}, value in (1, 3), "b" in "abc")
for attempt in ["subscript", "index", "range", "key", "len", "in", "assign", "kind"]:
    try:
        if attempt == "subscript":
            five: Any = 5
            print(five[0])
        elif attempt == "index":
            print(read_any([1])["x"])
        elif attempt == "range":
            print(read_any([1])[3])
        elif attempt == "key":
            print(read_any({"a": 1})["b"])
        elif attempt == "len":
            print(len(read_any(5)))
        elif attempt == "in":
            print(1 in read_any(5))
        elif attempt == "assign":
            text: Any = "abc"
            text[0] = "z"
        else:
            print(1 in read_any("abc"))
    except (TypeError, IndexError, KeyError) as error:
        # CPython 3.13 words `in` of a value that is no container otherwise than 3.12.
        if attempt == "in":
            print(type(error).__name__)
        else:
            print(type(error).__name__, error)
