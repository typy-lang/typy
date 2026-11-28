# typy-test: FFI-10
# typy-expect: accepted
# typy-python: 3.14
import ctypes

libc = ctypes.CDLL(None)
libc.toupper.argtypes = [ctypes.c_char]
libc.toupper.restype = ctypes.c_char
print(libc.toupper(b"q"), libc.toupper(99))
try:
    libc.toupper(b"ab")
except ctypes.ArgumentError as error:
    print("ArgumentError", error)
try:
    libc.toupper(300)
except ctypes.ArgumentError as error:
    print("ArgumentError", error)
