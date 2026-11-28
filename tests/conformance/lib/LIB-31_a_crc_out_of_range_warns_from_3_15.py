# typy-test: LIB-31
# typy-expect: accepted
# typy-python: 3.15
# `crc_hqx` keeps the low bits of any `int`, and from Python 3.15 warns for one that fits in
# no 32-bit integer, for the line that calls it.
import binascii

print(binascii.crc_hqx(b"123456789", 2**40 + 7), binascii.crc_hqx(b"", -(2**31) - 1))
print(binascii.crc_hqx(b"x", 2**32 - 1))
