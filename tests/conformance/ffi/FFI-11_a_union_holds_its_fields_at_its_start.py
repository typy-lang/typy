# typy-test: FFI-11
# typy-expect: accepted
import ctypes


class Number(ctypes.Union):
    _fields_ = [("whole", ctypes.c_int), ("real", ctypes.c_double), ("text", ctypes.c_char * 3)]


number = Number()
number.whole = 65
print(ctypes.sizeof(Number), number.text, number.whole)
number.real = 1.5
print(number.real, Number(7).whole, Number(real=2.0).real)
