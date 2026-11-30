# typy-test: FFI-09
# typy-expect: accepted
import copy
import ctypes
import re
from typing import Any, Callable

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int
libc.strlen.argtypes = [ctypes.c_char_p]
libc.strlen.restype = ctypes.c_size_t
libc.memset.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_size_t]
libc.memset.restype = ctypes.c_void_p


def apply(function: Callable[[int], int], value: int) -> int:
    return function(value)


absolute = libc.abs
length = libc.strlen
print(absolute(-3), length(b"four"), absolute is libc.abs, absolute == libc.abs)
print(apply(libc.abs, -5), sorted([-3, 1, -2], key=libc.abs))
print(list(map(libc.abs, [-1, -2])), [function(-7) for function in [absolute]])
truth: Callable[[bool], int] = libc.abs
print(truth(True), type(absolute).__name__)
held: Any = libc.abs
print(held(-8))
buffer = ctypes.create_string_buffer(b"abc")
fill: Callable[[int, int, int], int | None] = libc.memset
fill(ctypes.addressof(buffer), ord("z"), 2)
print(buffer.value)
pattern = r"<_FuncPtr object at 0x[0-9a-f]+>"
print(re.fullmatch(pattern, repr(absolute)) is not None)
try:
    copy.copy(absolute)
except ValueError as error:
    print("ValueError", error)
try:
    copy.deepcopy([absolute])
except ValueError as error:
    print("ValueError", error)
