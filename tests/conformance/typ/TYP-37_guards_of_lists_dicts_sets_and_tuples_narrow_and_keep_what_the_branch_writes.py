# typy-test: TYP-37
# typy-python: 3.13
# typy-expect: accepted
from typing import Any, TypeGuard, TypeIs


class Node:
    def __init__(self, name: str) -> None:
        self.name = name


def str_map(value: Any) -> TypeGuard[dict[str, str]]:
    return isinstance(value, dict) and all(isinstance(key, str) for key in value)


def node_list(value: object) -> TypeIs[list[Node]]:
    return isinstance(value, list) and all(isinstance(item, Node) for item in value)


def int_set(value: object) -> TypeGuard[set[int]]:
    return isinstance(value, set)


def float_tuple(value: object) -> TypeGuard[tuple[float, ...]]:
    return isinstance(value, tuple)


def run() -> None:
    data: Any = {"a": "x"}
    if str_map(data):
        data["b"] = "y"
    print(data)
    nodes: object = [Node("p"), Node("q")]
    if node_list(nodes):
        print([node.name for node in nodes])
    else:
        print("no")
    other: object = 5
    if node_list(other):
        print("nodes")
    else:
        print("not nodes", other)
    numbers: object = {1, 2}
    if int_set(numbers):
        print(sorted(numbers), sum(numbers))
    point: object = (1.5, 2.5)
    if float_tuple(point):
        print(sum(point, 0.0))


run()
