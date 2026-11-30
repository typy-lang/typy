# typy-test: FFI-16
# typy-expect: rejected E0201 at 6:8
import ctypes

buffer = ctypes.create_string_buffer(4)
ctypes.memset(buffer, 0, 4)
