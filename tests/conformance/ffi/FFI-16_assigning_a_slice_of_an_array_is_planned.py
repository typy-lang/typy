# typy-test: FFI-16
# typy-expect: rejected E0201 at 6:1
import ctypes

numbers = (ctypes.c_int * 3)()
numbers[0:2] = [5, 6]
