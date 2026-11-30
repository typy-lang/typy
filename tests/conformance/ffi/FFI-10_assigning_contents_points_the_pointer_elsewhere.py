# typy-test: FFI-10
# typy-expect: accepted
import ctypes

target = ctypes.pointer(ctypes.c_int(1))
target.contents = ctypes.c_int(42)
print(target.contents.value, target[0])
other = ctypes.c_int(7)
target.contents = other
other.value = 8
print(target[0])
