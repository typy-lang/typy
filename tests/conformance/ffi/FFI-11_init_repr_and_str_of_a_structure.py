# typy-test: FFI-11
# typy-expect: accepted
import ctypes


class Pair(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]

    def __init__(self, x: int) -> None:
        super().__init__(x * 2, y=1)

    def __repr__(self) -> str:
        return f"Pair({self.x}, {self.y})"

    def __str__(self) -> str:
        return "pair " + str(self.x)


pair = Pair(3)
print(pair.x, pair.y, repr(pair), str(pair), [pair])
print(pair)
