# typy-test: CLS-02
# typy-expect: accepted
# An attribute of what a call returns takes a value of the type it holds, which is
# held as an optional when the attribute is declared `T | None`.
class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Node | None = None

    def last(self) -> "Node":
        return self

    def push(self, other: "Node") -> None:
        self.last().next = other


first = Node(1)
first.push(Node(2))
print(first.next is not None)
