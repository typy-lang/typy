# typy-test: FFI-10
# typy-expect: accepted
import ctypes
from typing import Final

SIZE: Final = 3
WIDE: Final = SIZE * 2 + 1


class Record(ctypes.Structure):
    _fields_ = [
        ("name", ctypes.c_char * WIDE),
        ("grid", (ctypes.c_int * 2) * SIZE),
        ("next", ctypes.POINTER(ctypes.POINTER(ctypes.c_int))),
    ]


record = Record()
record.name = b"abc"
record.grid[2][1] = 9
print(record.name, record.grid[2][1], ctypes.sizeof(Record), bool(record.next))
