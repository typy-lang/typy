# typy-test: TYP-38
# typy-expect: accepted
# Assigning a value that is not None narrows the attribute's path, so a tree is built
# through the attributes it has just assigned.


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.left: Node | None = None
        self.right: Node | None = None


class Queue:
    def __init__(self) -> None:
        self.head: Node | None = None
        self.tail: Node | None = None

    def push(self, value: int) -> None:
        node = Node(value)
        if self.tail is None:
            self.head = node
            self.tail = node
            return
        self.tail.right = node
        self.tail = node


def build() -> Node:
    tree = Node(1)
    tree.left = Node(2)
    tree.right = Node(3)
    tree.left.left = Node(4)
    tree.left.right = Node(5)
    return tree


def preorder(node: Node | None) -> list[int]:
    if node is None:
        return []
    return [node.value, *preorder(node.left), *preorder(node.right)]


print(preorder(build()))
queue = Queue()
for value in [7, 8, 9]:
    queue.push(value)
print(preorder(queue.head))
