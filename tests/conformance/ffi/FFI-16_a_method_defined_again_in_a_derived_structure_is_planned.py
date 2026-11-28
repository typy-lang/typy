# typy-test: FFI-16
# typy-expect: rejected E0201 at 14:5
import ctypes


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int)]

    def size(self) -> int:
        return 1


class Point3(Point):
    def size(self) -> int:
        return 2
