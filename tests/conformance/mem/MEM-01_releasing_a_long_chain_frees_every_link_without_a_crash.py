# typy-test: MEM-01
# typy-expect: accepted
# Releasing the head of a chain far longer than the stack is deep frees every link, as
# CPython's trashcan does, whatever holds the next link.
from __future__ import annotations


class Node:
    def __init__(self, value: int, child: Node | None) -> None:
        self.value = value
        self.child = child


def node_chain(count: int) -> Node | None:
    head: Node | None = None
    for value in range(count):
        head = Node(value, head)
    return head


def list_chain(count: int) -> list[object]:
    head: list[object] = []
    for value in range(count):
        head = [value, head]
    return head


def dict_chain(count: int) -> dict[str, object]:
    head: dict[str, object] = {}
    for value in range(count):
        head = {"next": head, "value": value}
    return head


def tuple_chain(count: int) -> tuple[int, object]:
    head: tuple[int, object] = (0, None)
    for value in range(count):
        head = (value, head)
    return head


nodes = node_chain(300000)
print("nodes", nodes.value if nodes is not None else -1)
nodes = None
lists = list_chain(300000)
print("lists", len(lists))
lists = []
dicts = dict_chain(300000)
print("dicts", dicts["value"])
dicts = {}
tuples = tuple_chain(300000)
print("tuples", tuples[0])
tuples = (0, None)
print("released")
