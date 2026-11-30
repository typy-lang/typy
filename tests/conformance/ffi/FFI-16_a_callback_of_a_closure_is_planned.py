# typy-test: FFI-16
# typy-expect: rejected E0201 at 9:18
import ctypes

Unary = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int)


def scaled(scale: int) -> int:
    return Unary(lambda value: value * scale)(2)
