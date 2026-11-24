# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value holds a value of any type, does what every object does, narrows by
# `isinstance`, and passes to a declared type that it holds.
from typing import Any


class Node:
    def __init__(self, data: Any) -> None:
        self.data = data
        self.next: Node | None = None


def describe(value: Any) -> str:
    if isinstance(value, bool):
        return f"bool {not value}"
    if isinstance(value, int):
        return f"int {value + 1}"
    if isinstance(value, str):
        return "str " + value.upper()
    if value is None:
        return "none"
    return repr(value)


def reverse_array(items: list[Any]) -> list[Any]:
    return items[::-1]


def as_int(value: Any) -> int:
    return value


head = Node(3)
head.next = Node("x")
values: list[Any] = [1, "a", None, 2.5, True]
values.append([1, 2])
table: dict[str, Any] = {"n": 1, "s": "x"}
table["l"] = [3]
print(head.data, head.next.data, head.data == 3, head.next.data != "y", head.data is None)
print(describe(1), describe("a"), describe(None), describe(2.5), describe(False))
print(values, len(values), values[1], reverse_array(values)[0], "a" in values)
print(table, table["n"], table.get("s"), table.get("missing"))
print(as_int(head.data) + 1, str(head.next.data), hash(head.data) == hash(3))
print(bool(head.data), f"{head.next.data}!", type(head.data).__name__)
