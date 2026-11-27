# typy-test: LIB-01, CLS-07
# typy-expect: accepted
# `min` and `max` of several values compare them as of one list, through their class's
# comparison methods, in the order CPython calls them.
from datetime import date


class D:
    def __init__(self, n: int) -> None:
        self.n = n

    def __lt__(self, other: "D") -> bool:
        print("lt", self.n, other.n)
        return self.n < other.n

    def __gt__(self, other: "D") -> bool:
        print("gt", self.n, other.n)
        return self.n > other.n

    def __repr__(self) -> str:
        return f"D({self.n})"


class E(D):
    pass


print(max(D(1), D(3), D(2)), min(D(2), D(1), D(1)))
print(max(E(1), E(4)), min(date(2024, 1, 2), date(2023, 5, 1)))
print(max(True, False), min(b"b", b"a"), max((1, 2), (1, 3)), min([3], [2, 9]))
print(max(D(5), D(5)) is not None, max(D(1), D(2), key=lambda d: -d.n))
