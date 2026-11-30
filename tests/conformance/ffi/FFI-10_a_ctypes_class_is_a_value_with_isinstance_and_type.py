# typy-test: FFI-10
# typy-expect: accepted
import ctypes

kind = ctypes.c_int
number = kind(5)
print(kind, kind(7).value, number.value, ctypes.c_double * 2)
print(isinstance(number, ctypes.c_int), isinstance(number, ctypes.c_long))
print(type(number) is ctypes.c_int, type(number).__name__, kind.__name__)


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int)]


shape = Point
print(shape(3).x, isinstance(Point(), Point), type(Point()).__name__)
