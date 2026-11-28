# typy-test: FFI-10
# typy-expect: accepted
import ctypes

count = 4
doubles = (ctypes.c_double * count)()
doubles[3] = 2.5
print(len(doubles), ctypes.sizeof(doubles), list(doubles), ctypes.sizeof(ctypes.c_int * count))
print((ctypes.c_int * count) is (ctypes.c_int * 4), isinstance(doubles, ctypes.c_double * 4))
print(type(doubles).__name__, ctypes.c_int * count)
try:
    print(ctypes.c_int * (count - 5))
except ValueError as error:
    print("ValueError", error)
