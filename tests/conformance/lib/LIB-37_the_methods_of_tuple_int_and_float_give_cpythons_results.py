# typy-test: LIB-37
# typy-expect: accepted
# The methods of tuple, int and float that typed programs call give CPython's results
# and errors, a fixed tuple of one item type counting and searching as any tuple.
point = (1.5, 2.5, 1.5)
pair = (3, 4)
print(point.count(1.5), point.index(2.5), pair.count(5), pair.index(4))
for value in (0, 1, 255, 256, -256, 2**64, -(2**100) + 1):
    print(value.bit_length(), value.bit_count(), value.as_integer_ratio())
print((1000).to_bytes(2, "big"), (1000).to_bytes(4, byteorder="little"), (-1).to_bytes(2, "big", signed=True))
print((5).to_bytes(), (2**70).to_bytes(9, "little"))
print(int.from_bytes(b"\x03\xe8"), int.from_bytes(b"\xfc\x00", "big", signed=True), int.from_bytes([1, 0], "little"))
print(int.from_bytes(bytearray(b"\x01\x02"), "big"), int.from_bytes((255, 255), "big", signed=True))
for number in (0.1, -2.5, 3.0, 1e300, 5e-324, 0.0):
    print(number.as_integer_ratio(), number.is_integer())
for case in [lambda: (256).to_bytes(1, "big"), lambda: (-1).to_bytes(1, "big"), lambda: (1).to_bytes(1, "middle")]:
    try:
        print(case())
    except (OverflowError, ValueError) as error:
        print(type(error).__name__, error)
try:
    print(int.from_bytes(b"\x01", "sideways"))
except ValueError as error:
    print("ValueError", error)
for bad in (float("inf"), float("nan")):
    try:
        print(bad.as_integer_ratio())
    except (OverflowError, ValueError) as error:
        print(type(error).__name__, error)
try:
    point.index(9.0)
except ValueError as error:
    print("ValueError", error)
