# typy-test: FFI-11
# typy-expect: accepted
import ctypes


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]
    ORIGIN = "o"

    def total(self) -> int:
        return self.x + self.y

    def moved(self, by: int, scale: int = 1) -> "Point":
        return Point(self.x + by * scale, self.y)

    @property
    def twice(self) -> int:
        return self.x * 2

    @twice.setter
    def twice(self, value: int) -> None:
        self.x = value // 2

    @staticmethod
    def make() -> "Point":
        return Point(7, 8)

    @classmethod
    def build(cls, value: int) -> "Point":
        return cls(value, value)


class Point3(Point):
    _fields_ = [("z", ctypes.c_int)]


point = Point(3, 4)
print(point.total(), point.moved(2).x, point.moved(1, scale=3).x, point.twice, Point.ORIGIN)
point.twice = 10
Point.ORIGIN = "p"
print(point.x, Point.make().total(), Point.build(5).y, Point.total(point), point.ORIGIN)
print(type(Point3.build(2)).__name__, Point3(1, 2, 3).total())
