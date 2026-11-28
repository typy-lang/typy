# typy-test: FFI-10
# typy-expect: accepted
import ctypes

libc = ctypes.CDLL(None)
libc.memset.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_size_t]
libc.memset.restype = ctypes.c_void_p
number = ctypes.c_int(3)
reference = ctypes.byref(number)
libc.memset(reference, 0, 4)
print(number.value, type(reference).__name__, bool(reference))
pair = (ctypes.c_char * 4)(b"a", b"b", b"c", b"d")
libc.memset(ctypes.byref(pair, 2), 0x7A, 2)
print(pair.raw)
