# typy-test: LIB-39
# typy-expect: accepted
# `count`, `find`, `rfind`, `index` and `rindex` of `bytes` and of a bytearray take an `int`
# as the one byte it is, also between bounds, a `bool` as 0 or 1, and raise CPython's
# `ValueError` for an `int` outside 0 to 255 and for a byte `index` does not find.
data = b"hello"
mutable = bytearray(b"hello")
print(data.count(108), data.find(108), data.rfind(108), data.index(101), data.rindex(108))
print(mutable.count(108), mutable.find(111), mutable.rfind(104), mutable.index(108))
print(data.find(108, 3), data.count(108, 0, 3), data.find(122), data.rfind(104, 1))
print(b"\x00\x01".find(True), b"\x00\x01".count(False))
for value in [256, -1]:
    try:
        data.find(value)
    except ValueError as error:
        print("ValueError", error)
try:
    data.index(122)
except ValueError as error:
    print("ValueError", error)
