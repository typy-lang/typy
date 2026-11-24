# typy-test: TYP-38
# typy-expect: accepted
# A test that an attribute is not None narrows the attribute's path, as mypy narrows it:
# an `is not None` test, a truth test, an early return, a conditional expression and a
# `while` loop, also through more than one attribute.
from collections.abc import Iterator


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.left: Node | None = None
        self.right: Node | None = None

    def __iter__(self) -> Iterator[int]:
        if self.left:
            for value in self.left:
                yield value
        yield self.value
        if self.right is not None:
            for value in self.right:
                yield value

    def depth(self) -> int:
        left = self.left.depth() if self.left else 0
        right = self.right.depth() if self.right is not None else 0
        return max(left, right) + 1


class Tree:
    def __init__(self) -> None:
        self.root: Node | None = None


def leftmost(tree: Tree) -> int:
    if tree.root is None:
        return -1
    node = tree.root
    while node.left is not None:
        node = node.left
    return node.value


def grandchild(tree: Tree) -> int:
    if tree.root is not None and tree.root.right is not None:
        return tree.root.right.value
    return 0


tree = Tree()
print(leftmost(tree), grandchild(tree))
root = Node(4)
root.left = Node(2)
root.right = Node(6)
tree.root = root
print(leftmost(tree), grandchild(tree), root.depth(), list(root))
