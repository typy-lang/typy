# typy-test: FFI-11
# typy-expect: rejected E0430 at 5:1
import ctypes

class Bits(ctypes.Structure):
    _fields_ = [("a", ctypes.c_double, 3)]
