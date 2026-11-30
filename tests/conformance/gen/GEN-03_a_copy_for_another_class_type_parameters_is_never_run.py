# typy-test: GEN-03
# typy-expect: accepted
# A copy of a generic class with comparison methods, made for the type parameters of another
# generic class that names it, is checked but never run, so it has no comparison of its own.
class Plain[K, V]:
    def __init__(self, key: K, value: V) -> None:
        self.key = key
        self.value = value

    def __eq__(self, other: object, /) -> bool:
        return isinstance(other, Plain)

    def __len__(self) -> int:
        return 1


class View[K, V]:
    def __init__(self, held: Plain[K, V]) -> None:
        self.held = held

    def same(self, other: Plain[K, V]) -> bool:
        return self.held == other and bool(other)


plain = Plain("a", 1)
print(View(plain).same(plain), View(plain).held == plain, [plain] == [Plain("b", 2)])
