# typy-test: FFI-09
# typy-expect: rejected E0203 at 8:8
import ctypes

libc = ctypes.CDLL(None)
libc.memset.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_size_t]
libc.memset.restype = ctypes.c_void_p
fill = libc.memset
