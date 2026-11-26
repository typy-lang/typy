# typy-test: CLS-48
# typy-expect: accepted
# An instance of a class derived from `list` is a list, ordered, compared and written as one,
# with the list's methods and its own, made from what `list()` takes.
class Stack(list[int]):
    def top(self) -> int:
        return self[-1]


class Labelled(list[str]):
    def __init__(self, label: str) -> None:
        super().__init__()
        self.label = label

    def __str__(self) -> str:
        return self.label + ": " + ", ".join(self)


stack = Stack([3, 1])
stack.append(2)
print(stack, stack.top(), len(stack), sorted(stack), stack == [3, 1, 2], stack < [4])
print(isinstance(stack, list), type(stack).__name__, stack[1:], list(reversed(stack)))
labelled = Labelled("names")
labelled.extend(["a", "b"])
print(labelled, repr(labelled), labelled.label, [x.upper() for x in labelled])
empty = Stack()
print(empty, bool(empty), bool(stack))
