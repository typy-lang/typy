# typy-test: TYP-38
# typy-expect: rejected E0412 at 15:16
# Assigning the variable a path starts from ends what a test showed of the path.


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Node | None = None


def second(node: Node) -> int:
    if node.next is not None:
        node = Node(0)
        return node.next.value
    return -1


print(second(Node(1)))
