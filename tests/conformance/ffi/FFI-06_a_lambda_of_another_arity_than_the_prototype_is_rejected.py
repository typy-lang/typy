# typy-test: FFI-06
# typy-expect: rejected E0404 at 6:7
import ctypes

Unary = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int)
Unary(lambda a, b: a + b)
