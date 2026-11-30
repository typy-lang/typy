# typy-test: GEN-19
# typy-expect: accepted
# Inside a generic class's body a call of the class where its own type is declared makes the
# copy of the class the body is checked for.
class Bag[T]:
    def __init__(self) -> None:
        self.items: list[T] = []

    def add(self, item: T) -> "Bag[T]":
        made: Bag[T] = Bag()
        made.items = self.items + [item]
        return made


words: Bag[str] = Bag()
print(words.add("a").add("b").items, Bag[int]().add(3).items)
