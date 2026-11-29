# typy-test: FFI-09
# typy-expect: rejected E0430 at 12:12
import ctypes

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int
other = ctypes.CDLL(None)


def absolute(library: ctypes.CDLL) -> int:
    return library.abs(-1)
