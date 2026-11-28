# typy-test: FFI-10
# typy-expect: rejected E0404 at 5:36
import ctypes

ctypes.cast(ctypes.c_char_p(b"x"), ctypes.c_int)
