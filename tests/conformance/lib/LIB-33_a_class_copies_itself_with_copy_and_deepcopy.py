# typy-test: LIB-33
# typy-expect: accepted
# `copy.copy` calls a class's own `__copy__`, and `copy.deepcopy` its `__deepcopy__` with the
# memo, which the method passes on; a subclass inherits them, and an exception the method
# raises comes out of the call.
import copy
from typing import Any, Self


class Node:
    def __init__(self, name: str, children: list[str]) -> None:
        self.name = name
        self.children = children

    def __copy__(self) -> Self:
        print("copy of", self.name)
        return self

    def __deepcopy__(self, memo: dict[int, Any]) -> "Node":
        print("deep copy of", self.name)
        return Node(self.name + "'", copy.deepcopy(self.children, memo))


class Leaf(Node):
    pass


node = Node("a", ["x"])
print(copy.copy(node).name)
nodes = copy.deepcopy([node, node])
nodes[0].children.append("y")
print(nodes[0].name, nodes[1].name, nodes[0].children, node.children)
print(copy.copy(Leaf("leaf", [])).name)


class Holder:
    def __init__(self) -> None:
        self.inner = Node("held", ["z"])


print(copy.deepcopy(Holder()).inner.name)


class Refusing:
    def __copy__(self) -> "Refusing":
        raise ValueError("no copies")


try:
    copy.copy(Refusing())
except ValueError as error:
    print("ValueError", error)
