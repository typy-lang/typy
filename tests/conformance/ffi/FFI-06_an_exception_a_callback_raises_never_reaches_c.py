# typy-test: FFI-06
# typy-expect: accepted
import ctypes

libc = ctypes.CDLL(None)
IntPointer = ctypes.POINTER(ctypes.c_int)
Compare = ctypes.CFUNCTYPE(ctypes.c_int, IntPointer, IntPointer)
libc.qsort.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, Compare]
libc.qsort.restype = None


def refuse(a: IntPointer, b: IntPointer) -> int:
    raise ValueError("the callback refuses")


values = (ctypes.c_int * 2)(2, 1)
libc.qsort(values, 2, ctypes.sizeof(ctypes.c_int), Compare(refuse))
print("qsort returned")
