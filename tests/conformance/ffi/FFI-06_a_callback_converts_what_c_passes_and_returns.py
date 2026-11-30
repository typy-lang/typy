# typy-test: FFI-06
# typy-expect: accepted
import ctypes
import math
import re

Unary = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int)
Halve = ctypes.CFUNCTYPE(ctypes.c_double, ctypes.c_double)
Truth = ctypes.CFUNCTYPE(ctypes.c_bool, ctypes.c_int)
Length = ctypes.CFUNCTYPE(ctypes.c_size_t, ctypes.c_char_p)
Same = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)
Notify = ctypes.CFUNCTYPE(None)


class Table(ctypes.Structure):
    _fields_ = [("apply", Unary), ("count", ctypes.c_int)]


class Steps:
    @staticmethod
    def next(value: int) -> int:
        return value + 1


def double(value: int) -> int:
    return value * 2


def through(function: Unary, value: int) -> int:
    return function(value)


def made() -> Unary:
    return Unary(lambda value: value + 100)


print(Unary(double)(21), Unary(abs)(-4), Unary(Steps.next)(1), made()(1))
print(Unary(lambda value: value)(2**40), Unary(double)(True))
print(Halve(lambda value: value / 2)(3), Halve(math.sqrt)(16.0))
print(Truth(lambda value: value)(3), Truth(lambda value: value)(0))
print(Length(lambda text: 0 if text is None else len(text))(b"four"))
print(Same(lambda address: address)(None), Same(lambda address: address)(16))
print(Notify(lambda: print("notified"))())
table = Table()
print(bool(table.apply), table.count)
table.apply = Unary(double)
print(table.apply(5), through(table.apply, 6), through(Unary(double), 7))
print([function(-3) for function in [Unary(double), Unary(abs)]])
pattern = r"<CFunctionType object at 0x[0-9a-f]+>"
print(re.fullmatch(pattern, repr(Unary(double))) is not None, bool(Unary()))
