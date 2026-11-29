# typy-test: FFI-09
# typy-expect: accepted
import copy
import ctypes
import re

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int
other = ctypes.CDLL(None)
other.abs.argtypes = [ctypes.c_int]
other.abs.restype = ctypes.c_int


def absolute(library: ctypes.CDLL, value: int) -> int:
    return library.abs(value)


class Holder:
    def __init__(self, library: ctypes.CDLL) -> None:
        self.library = library

    def absolute(self, value: int) -> int:
        return self.library.abs(value)


held = libc
libraries = [libc, other]
print(held.abs(-1), held is libc, held == libc, libc is other, libc == other)
print(absolute(libc, -2), absolute(other, -3), Holder(other).absolute(-4))
print([library.abs(-5) for library in libraries], libraries[1]._name)
print(type(libc).__name__, type(libc), libc._name)
pattern = r"<CDLL 'None', handle [0-9a-f]+ at 0x[0-9a-f]+>"
print(re.fullmatch(pattern, repr(libc)) is not None, str(libc) == repr(libc))
names = {libc: "libc", other: "other"}
print(names[held], len(names), bool(libc))
chosen = libc if len(names) > 5 else other
print(chosen is other)
shallow = copy.copy(libc)
print(shallow is libc, shallow.abs(-6), type(shallow).__name__)
try:
    copy.deepcopy(libc)
except ValueError as error:
    print("ValueError", error)
