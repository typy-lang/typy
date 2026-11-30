# typy-test: TYP-38
# typy-expect: rejected E0412 at 15:12
# Assigning None to a narrowed attribute ends the narrowing, as mypy ends it.


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Node | None = None


def second(node: Node) -> int:
    node.next = Node(2)
    node.next = None
    return node.next.value


print(second(Node(1)))
