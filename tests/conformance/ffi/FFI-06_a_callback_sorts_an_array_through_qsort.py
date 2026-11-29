# typy-test: FFI-06
# typy-expect: accepted
import ctypes

libc = ctypes.CDLL(None)
IntPointer = ctypes.POINTER(ctypes.c_int)
Compare = ctypes.CFUNCTYPE(ctypes.c_int, IntPointer, IntPointer)
libc.qsort.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, Compare]
libc.qsort.restype = None
Six = ctypes.c_int * 6


def ascending(a: IntPointer, b: IntPointer) -> int:
    return a[0] - b[0]


def sort(values: Six, order: Compare) -> None:
    libc.qsort(values, len(values), ctypes.sizeof(ctypes.c_int), order)


values = Six(5, -1, 4, 2, 3, 0)
libc.qsort(values, 6, ctypes.sizeof(ctypes.c_int), Compare(ascending))
print(list(values))
sort(values, Compare(lambda a, b: b[0] - a[0]))
print(list(values))
callback = Compare(ascending)
print(type(callback).__name__, bool(callback), ctypes.sizeof(Compare))
print(callback(ctypes.pointer(ctypes.c_int(3)), ctypes.pointer(ctypes.c_int(1))))
