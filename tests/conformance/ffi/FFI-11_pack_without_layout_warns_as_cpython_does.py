# typy-test: FFI-11
# typy-expect: accepted
# typy-python: 3.14
import ctypes


class Packed(ctypes.Structure):
    _pack_ = 1
    _fields_ = [("a", ctypes.c_char), ("b", ctypes.c_int)]


print(ctypes.sizeof(Packed))
