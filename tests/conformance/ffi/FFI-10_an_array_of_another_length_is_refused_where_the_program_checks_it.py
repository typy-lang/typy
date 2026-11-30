# typy-test: FFI-10
# typy-expect: accepted
import ctypes

length = 3
rows = ((ctypes.c_int * length) * 2)()
rows[1] = (ctypes.c_int * 3)(7, 8, 9)
print([list(row) for row in rows])
try:
    rows[0] = (ctypes.c_int * 4)()
except TypeError as error:
    print("TypeError", error)
