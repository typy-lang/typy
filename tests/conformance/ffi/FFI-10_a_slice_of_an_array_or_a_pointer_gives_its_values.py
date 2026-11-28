# typy-test: FFI-10
# typy-expect: accepted
import ctypes

ints = (ctypes.c_int * 4)(1, 2, 3, 4)
print(ints[0:2], ints[::2], ints[-3:], ints[::-1], ints[5:9])
pointer = ctypes.cast(ints, ctypes.POINTER(ctypes.c_int))
print(pointer[:2], pointer[3:0:-1], pointer[1:1])
for broken in [0, 1]:
    try:
        print(pointer[1:] if broken else pointer[0:2:0])
    except ValueError as error:
        print("ValueError", error)
text = ctypes.create_string_buffer(b"hello")
print(text[1:4], text[::2], (ctypes.c_wchar * 3)("a", "b", "c")[0:2])
floats = (ctypes.c_double * 2)(1.5, 2.5)
flags = (ctypes.c_bool * 2)(True, False)
print(floats[:], flags[:], (ctypes.c_char_p * 2)(b"x", None)[:])
