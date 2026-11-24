# typy-test: TYP-38
# typy-expect: rejected E0412 at 17:22
# A loop whose body assigns an attribute reads it at the top of each pass, before that
# assignment, so a test before the loop does not narrow it inside.


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.next: Node | None = None


def total(node: Node) -> int:
    found = 0
    if node.next is not None:
        while found < 10:
            found += node.next.value
            node.next = None
    return found


print(total(Node(1)))
