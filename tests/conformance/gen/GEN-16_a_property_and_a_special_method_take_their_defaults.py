# typy-test: GEN-16
# typy-expect: accepted
# typy-python: 3.13
# A property, and a special method no operator passes a value to, is called with nothing
# that gives its type parameters, so each takes its default.
class Size:
    def __init__(self) -> None:
        self.kept = 3

    @property
    def value[T = int](self) -> list[T]:
        items: list[T] = []
        return items

    @property
    def count[T = str](self) -> int:
        names: list[T] = []
        return len(names) + self.kept

    def __len__[T = int](self) -> int:
        return self.kept

    def __str__[T = float](self) -> str:
        zero: T = 0.5
        return "Size " + str(zero)


size = Size()
print(size.value, size.count, len(size), str(size), size)
print("yes" if size else "no")
