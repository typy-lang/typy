# typy-test: FFI-16
# typy-expect: rejected E0201 at 8:5
import ctypes


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int)]
    def __eq__(self, other: object) -> bool:
        return True
