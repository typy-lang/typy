# typy-test: FFI-10
# typy-expect: accepted
import ctypes


class Named(ctypes.Structure):
    _fields_ = [("name", ctypes.c_char * 3), ("wide", ctypes.c_wchar * 3)]


named = Named(b"hi", "yo")
print(named.name, named.wide)
named.name = b"abc"
print(named.name)
try:
    named.name = b"abcd"
except ValueError as error:
    print("ValueError", error)
try:
    named.wide = "wxyz"
except ValueError as error:
    print("ValueError", error)
