# typy-test: FUN-07
# typy-expect: accepted
# `yield from` takes an instance of a class whose `__iter__` returns an iterator, or of an
# iterator class, also held as an `Iterator[int]`, and asks `iter()` of it as a `for` loop
# does.
from collections.abc import Iterator


class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.left: Node | None = None
        self.right: Node | None = None

    def __iter__(self) -> Iterator[int]:
        if self.left:
            yield from self.left
        yield self.value
        if self.right is not None:
            yield from self.right


class Countdown:
    def __init__(self, start: int) -> None:
        self.current = start

    def __iter__(self) -> "Countdown":
        return self

    def __next__(self) -> int:
        if self.current == 0:
            raise StopIteration
        self.current -= 1
        return self.current


def both(node: Node, start: int) -> Iterator[int]:
    yield from node
    yield from Countdown(start)


def passed(values: Iterator[int]) -> Iterator[int]:
    yield from values


root = Node(4)
root.left = Node(2)
root.left.right = Node(3)
root.right = Node(6)
print(list(root), list(both(root, 3)))
print(list(passed(Countdown(2))), list(passed(value * 2 for value in [7, 8])))
