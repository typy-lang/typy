# typy-test: GEN-11
# typy-expect: accepted
# A default of an attribute whose annotation names a type parameter of its generic class is
# one value every copy shares, as CPython shares it, and each instance holds it as the type
# of its own copy until it assigns the attribute.
class Box[T]:
    last: T | None = None
    count: int = 0
    label: str | T = "none"

    def __init__(self, item: T) -> None:
        self.item = item

    def keep(self, value: T) -> None:
        self.last = value
        self.count += 1


ints = Box(1)
texts = Box("a")
print(ints.last, texts.last, ints.label, Box.last, Box.count)
ints.keep(5)
texts.keep("b")
print(ints.last, texts.last, ints.count, texts.count, Box(2.5).last, Box(3).label)
