# typy-test: LIB-37
# typy-expect: rejected E0404 at 4:22
# int.from_bytes reads bytes, so CPython raises TypeError for a str.
print(int.from_bytes("ab", "big"))
