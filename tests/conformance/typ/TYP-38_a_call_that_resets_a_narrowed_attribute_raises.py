# typy-test: TYP-38
# typy-expect: accepted
# A call does not end the narrowing, as mypy keeps it. Each narrowed read checks the
# value, so one that a call set back to None raises CPython's exception for the use.


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Node | None = None
        self.items: list[int] | None = None

    def clear(self) -> None:
        self.next = None
        self.items = None

    def double(self) -> int:
        return self.value * 2


def read(node: Node) -> None:
    node.next = Node(3)
    node.items = [1, 2]
    node.clear()
    try:
        print(node.next.value)
    except AttributeError as error:
        print("AttributeError:", error)
    try:
        print(node.next.double())
    except AttributeError as error:
        print("AttributeError:", error)
    try:
        for item in node.items:
            print(item)
    except TypeError as error:
        print("TypeError:", error)


def kept(node: Node) -> int:
    node.next = Node(5)
    print(node.double())
    return node.next.value


read(Node(1))
print(kept(Node(2)))
