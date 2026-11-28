# typy-test: FFI-11
# typy-expect: accepted
# typy-python: 3.14
import ctypes


class Bits(ctypes.Structure):
    _fields_ = [
        ("low", ctypes.c_uint, 3),
        ("signed", ctypes.c_int, 4),
        ("byte", ctypes.c_ubyte, 7),
        ("wide", ctypes.c_longlong, 40),
        ("plain", ctypes.c_short),
    ]


class Flags(ctypes.Structure):
    _fields_ = [("on", ctypes.c_bool, 1), ("count", ctypes.c_uint8, 7)]


bits = Bits(5, -3, 100, 2**39 + 1, 9)
print(ctypes.sizeof(Bits), bits.low, bits.signed, bits.byte, bits.wide, bits.plain)
bits.low = 9
bits.signed = 8
print(bits.low, bits.signed)
flags = Flags()
flags.on = 2
flags.count = 300
print(flags.on, flags.count)
