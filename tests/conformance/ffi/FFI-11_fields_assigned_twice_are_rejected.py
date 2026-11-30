# typy-test: FFI-11
# typy-expect: rejected E0430 at 10:1
import ctypes


class Node(ctypes.Structure):
    _fields_ = [("value", ctypes.c_int)]


Node._fields_ = [("value", ctypes.c_int)]
