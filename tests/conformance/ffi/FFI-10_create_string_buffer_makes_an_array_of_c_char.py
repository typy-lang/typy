# typy-test: FFI-10
# typy-expect: accepted
import ctypes

buffer = ctypes.create_string_buffer(b"hi", 5)
print(buffer.value, buffer.raw, len(buffer), ctypes.sizeof(buffer))
buffer.value = b"hey"
print(buffer.raw, buffer[0], type(buffer).__name__)
print(ctypes.create_string_buffer(3).raw, ctypes.create_string_buffer(b"abc").raw)
print(ctypes.create_string_buffer(init=b"x", size=3).raw)
for size in [-1, 2]:
    try:
        ctypes.create_string_buffer(b"abcd", size)
    except ValueError as error:
        print("ValueError", error)
