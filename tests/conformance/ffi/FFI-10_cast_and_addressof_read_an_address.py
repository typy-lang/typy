# typy-test: FFI-10
# typy-expect: accepted
import ctypes

ints = (ctypes.c_int * 3)(1, 2, 3)
pointer = ctypes.cast(ints, ctypes.POINTER(ctypes.c_int))
print(pointer[0], pointer[2], ctypes.addressof(ints) == ctypes.cast(ints, ctypes.c_void_p).value)
print(ctypes.cast(1234, ctypes.c_void_p).value, ctypes.cast(None, ctypes.c_char_p).value)
print(ctypes.cast(b"hey", ctypes.c_char_p).value)
unsigned = ctypes.cast(ctypes.pointer(ctypes.c_int(-1)), ctypes.POINTER(ctypes.c_uint))
print(unsigned.contents.value)
