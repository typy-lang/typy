# typy-test: FFI-16
# typy-expect: rejected E0201 at 8:16
import ctypes

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int
print(libc.abs.restype)
