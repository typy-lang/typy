# typy-test: FFI-10
# typy-expect: accepted
# typy-python: 3.14
import ctypes

letter = ctypes.c_char(b"a")
print(letter.value, ctypes.c_char(66).value, ctypes.sizeof(ctypes.c_char), repr(letter))
letter.value = b"z"
print(letter.value, bool(ctypes.c_char()), bool(letter))
wide = ctypes.c_wchar(chr(233))
print(wide.value == chr(233), ctypes.sizeof(ctypes.c_wchar), repr(ctypes.c_wchar("x")))
try:
    letter.value = 300
except TypeError as error:
    print("TypeError", error)
try:
    wide.value = "ab"
except TypeError as error:
    print("TypeError", error)
