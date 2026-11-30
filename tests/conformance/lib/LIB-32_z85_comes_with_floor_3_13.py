# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.13
# `base64.z85encode` and `z85decode` are Python 3.13's: Z85 writes base 85 digits in the
# alphabet of ZeroMQ, and a character outside it raises `ValueError`.
import base64

print(base64.z85encode(b"\x86\x4f\xd2\x6f\xb5\x59\xf7\x5b"), base64.z85encode(b"abc"))
print(base64.z85decode(b"HelloWorld"), base64.z85decode("vpAZ"), base64.z85encode(b""))
for data in [b"0000", b"abcdefghij", bytes([0, 1, 2, 3, 4, 5, 6, 7])]:
    print(base64.z85decode(base64.z85encode(data)) == data)
for bad in [b"ab~", b"#####"]:
    try:
        base64.z85decode(bad)
    except ValueError:
        print("ValueError")
