# typy-test: GEN-15
# typy-expect: accepted
# A class derived from a copy of a generic class inherits the generic class's class
# methods, its type parameters standing for the copy's arguments and `cls` for the class it
# is called through, as in CPython; so does a class derived from that one.
class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    @classmethod
    def make(cls, item: T) -> "Box[T]":
        return cls(item)

    @classmethod
    def pair(cls, first: T, second: T) -> list[T]:
        both: list[T] = [first, second]
        return both

    @classmethod
    def label(cls) -> str:
        return cls.__name__


class IntBox(Box[int]):
    def doubled(self) -> int:
        return self.item * 2


class Deeper(IntBox):
    @classmethod
    def label(cls) -> str:
        return "deep " + cls.__name__


class TextBox(Box[str]):
    pass


made = IntBox.make(4)
print(type(made).__name__, made.item, IntBox(3).doubled(), Box.make("a").item)
print(IntBox.pair(1, 2), Deeper.pair(3, 4), TextBox.pair("a", "b"))
print(IntBox.label(), Deeper.label(), TextBox.label(), Box[str].label())
