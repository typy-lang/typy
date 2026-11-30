# typy-test: FFI-10
# typy-expect: accepted
import ctypes

libc = ctypes.CDLL(None)
libc.wcschr.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar]
libc.wcschr.restype = ctypes.c_wchar_p
text = ctypes.c_wchar_p("hello")
print(text.value, ctypes.c_wchar_p().value, bool(text))
text.value = "bye"
print(text.value, libc.wcschr("hello", "l"), libc.wcschr("hello", "z"))
