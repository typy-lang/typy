# typy-test: CLS-02
# typy-expect: accepted
# An attribute read through another attribute takes a value of the type it holds, which
# is held as an optional when the attribute is declared `T | None`.


class Leaf:
    def __init__(self, size: int) -> None:
        self.size = size
        self.left: Leaf | None = None


class Holder:
    def __init__(self) -> None:
        self.child = Leaf(1)


holder = Holder()
holder.child.left = Leaf(2)
left = holder.child.left
print(left is not None, left.size if left is not None else 0)
holder.child.left = None
print(holder.child.left is None)
