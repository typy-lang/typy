# typy-test: FFI-10
# typy-expect: rejected E0430 at 9:26
import ctypes

size = 4


class Record(ctypes.Structure):
    _fields_ = [("data", ctypes.c_char * size)]
