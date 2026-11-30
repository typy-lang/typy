# typy-test: FFI-10
# typy-expect: accepted
import ctypes

size = ctypes.sizeof
make = ctypes.pointer
number = ctypes.c_int(6)
print(size(ctypes.c_long), size(number), make(number).contents.value)
print(ctypes.sizeof, ctypes.CDLL)


def measure(value: ctypes.c_int) -> int:
    measured = ctypes.sizeof
    return measured(value)


print(measure(number))
