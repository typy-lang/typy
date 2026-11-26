# typy-test: GEN-09
# typy-expect: accepted
# A special method of a generic class may have type parameters of its own, which the value
# an operator passes gives, after the copy's type arguments.
class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def __eq__[U](self, other: U) -> bool:
        return str(other) == str(self.item)

    def __getitem__[K](self, key: K) -> tuple[T, K]:
        return (self.item, key)

    def __setitem__[K](self, key: K, item: T) -> None:
        print("set", key, "to", item)
        self.item = item


print(Box(1) == Box(2), Box(1) == 1, Box("a") == "a")
print(Box(1)["k"], Box("s")[2.5])
print(Box(4) in [Box(4)], Box(4) in [Box(5)])
box = Box(1)
box["k"] = 5
box[2.5] = 6
print(box.item)
