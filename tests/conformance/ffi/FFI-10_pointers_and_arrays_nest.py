# typy-test: FFI-10
# typy-expect: accepted
import ctypes

nested = ctypes.pointer(ctypes.pointer(ctypes.c_int(7)))
print(nested.contents.contents.value)
grid = ((ctypes.c_int * 2) * 2)()
grid[1][0] = 5
grid[0] = (ctypes.c_int * 2)(3, 4)
print(grid[1][0], [list(row) for row in grid], type(grid).__name__)
pointers = (ctypes.POINTER(ctypes.c_int) * 2)()
pointers[0] = ctypes.pointer(ctypes.c_int(9))
print(pointers[0].contents.value, bool(pointers[1]))
rows = ctypes.pointer((ctypes.c_int * 3)(1, 2, 3))
print(rows.contents[2])
