# typy-test: GEN-16
# typy-expect: accepted
# An operator, a subscript and `in` call a special method with type parameters through the
# copy for the types of the values they pass, as a call of any generic method does; a list
# that looks for an instance and a sort compare through the copy for the class itself.
class R:
    def __init__(self, value: int) -> None:
        self.value = value
        self.store: dict[str, str] = {}

    def __eq__[U](self, other: U) -> bool:
        return str(other) == str(self.value)

    def __add__[U](self, other: U) -> list[U]:
        return [other]

    def __radd__[U](self, other: U) -> tuple[U, int]:
        return (other, self.value)

    def __iadd__[U](self, other: U) -> "R":
        self.value += 1
        return self

    def __lt__[U: "R"](self, other: U) -> bool:
        return self.value < other.value

    def __getitem__[K](self, key: K) -> tuple[K, int]:
        return (key, self.value)

    def __setitem__[K](self, key: K, item: str) -> None:
        self.store[str(key)] = item

    def __delitem__[K](self, key: K) -> None:
        del self.store[str(key)]

    def __contains__[K](self, key: K) -> bool:
        return str(key) == str(self.value)


class Twice(R):
    def __add__[U](self, other: U) -> list[U]:
        return [other, other]


def combine[V](item: R, value: V) -> list[V]:
    return item + value


print(R(1) == R(1), R(1) == 1, R(1) != R(2), R(1) + "a", R(2) + 3)
print(1.5 + R(4), "s" + R(5), combine(R(1), None), combine(Twice(1), 2))
print(R(1) < R(2), R(3)[2.5], R(3)["k"], 3 in R(3), "x" in R(3))
print(R(1) in [R(2), R(3)], sorted([R(3), R(1), R(2)])[0].value)
r = R(5)
r += "x"
r[1] = "one"
r["k"] = "kay"
del r[1]
print(r.value, r.store)


class Counter:
    def __init__(self) -> None:
        self.counts: dict[str, int] = {}

    def __getitem__[K](self, key: K) -> int:
        return self.counts.get(str(key), 0)

    def __setitem__[K](self, key: K, value: int) -> None:
        self.counts[str(key)] = value


counter = Counter()
counter["a"] += 2
counter[1] += 5
counter["a"] += 1
print(counter.counts)
