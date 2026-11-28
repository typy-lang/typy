# typy-test: FFI-11
# typy-expect: accepted
# typy-python: 3.14
import ctypes


class Packed(ctypes.Structure):
    _layout_ = "ms"
    _pack_ = 1
    _fields_ = [("a", ctypes.c_char), ("b", ctypes.c_int)]


class Aligned(ctypes.Structure):
    _align_ = 16
    _fields_ = [("x", ctypes.c_int)]


class Inner(ctypes.Structure):
    _fields_ = [("p", ctypes.c_int), ("q", ctypes.c_int)]


class Outer(ctypes.Structure):
    _anonymous_ = ["inner"]
    _fields_ = [("t", ctypes.c_char), ("inner", Inner)]


outer = Outer()
outer.q = 4
print(ctypes.sizeof(Packed), ctypes.sizeof(Aligned), outer.q, outer.inner.q)
