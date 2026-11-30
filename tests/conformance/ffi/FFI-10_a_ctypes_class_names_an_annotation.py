# typy-test: FFI-10
# typy-expect: accepted
import ctypes
from ctypes import c_double


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]


def total(point: Point, scale: c_double, count: ctypes.c_int) -> float:
    return (point.x + point.y) * scale.value + count.value


print(total(Point(1, 2), c_double(1.5), ctypes.c_int(4)))
