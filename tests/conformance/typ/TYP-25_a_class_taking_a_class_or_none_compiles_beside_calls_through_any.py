# typy-test: TYP-25
# typy-expect: accepted
# A call through `Any` may reach the constructor of any class, so each class gets an entry
# that converts `Any` arguments to its parameters' types. A parameter of type `type[C] | None`
# has no such conversion, and the class still compiles; `itertools` makes such calls.
import itertools


class Box:
    def __init__(self, kind: type[ValueError] | None = None) -> None:
        self.kind = kind


print(Box().kind is None, Box(ValueError).kind is ValueError, list(itertools.repeat(1, 2)))
