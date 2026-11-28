# typy-test: LIB-31
# typy-expect: accepted
# The uuencode and quoted-printable codecs and `crc_hqx` of `binascii` give CPython's results:
# a sweep of data a seeded generator makes, then the edge cases and the errors of each.
import binascii
import random

generator = random.Random(31)
alphabet = b"ab =._\t\r\n\x00\x7f\x80\xff"


def made(size: int) -> bytes:
    return bytes([generator.choice(alphabet) for _ in range(size)])


uu_digest = 0
for size in range(46):
    data = made(size)
    for backtick in (False, True):
        encoded = binascii.b2a_uu(data, backtick=backtick)
        uu_digest = binascii.crc32(encoded, uu_digest)
        if binascii.a2b_uu(encoded) != data:
            print("uu round trip differs", size, backtick)
print("uu", uu_digest)
qp_digests: list[int] = []
for flags in range(8):
    digest = 0
    for size in [0, 1, 2, 5, 30, 75, 76, 77, 150, 300]:
        data = made(size)
        quotetabs, istext, header = flags & 1 == 1, flags & 2 == 2, flags & 4 == 4
        encoded = binascii.b2a_qp(data, quotetabs, istext, header)
        digest = binascii.crc32(encoded, digest)
        digest = binascii.crc32(binascii.a2b_qp(encoded, header), digest)
    qp_digests.append(digest)
print("qp", qp_digests)
print(binascii.b2a_uu(b"Cat"), binascii.b2a_uu(b""), binascii.b2a_uu(b"", backtick=True))
print(binascii.b2a_uu(b"\x00\x00\x00", backtick=True), binascii.a2b_uu(b"#0V%T"))
print(binascii.a2b_uu("#0V%T\n"), binascii.a2b_uu(b"$0V%T"), binascii.a2b_uu(b"#0V%T  ``\r\n"))
print(binascii.a2b_uu(b" "), binascii.a2b_uu(b"!````"))
for bad in [b"#0V%T x", b"#0V\x7fT", b"#0V%\x1f"]:
    try:
        binascii.a2b_uu(bad)
    except binascii.Error as error:
        print("Error", error)
for long_data in [b"x" * 45, b"x" * 46]:
    try:
        print(len(binascii.b2a_uu(long_data)))
    except binascii.Error as error:
        print("Error", error)
print(binascii.b2a_qp(b"a=b \t\nc_d."), binascii.b2a_qp(b"a=b \t\nc_d.", header=True))
print(binascii.b2a_qp(b"x\r\ny \r\n.\r\n"), binascii.b2a_qp(b"line\nend ", istext=False))
print(binascii.b2a_qp(b"tab\there", quotetabs=True), binascii.b2a_qp(b"\xe9t\xe9"))
print(binascii.b2a_qp(b"y" * 80), binascii.b2a_qp(b"=" * 30))
print(binascii.a2b_qp(b"a=3Db=\r\nc=\nd==e=4=XY=a5=A=_x_"), binascii.a2b_qp("x_y", header=True))
print(binascii.a2b_qp(b"soft=\rbreak\nrest="), binascii.a2b_qp(""))
for crc in [0, 1, 0xFFFF, 0x12345, -1, -2**31, 2**32 - 1]:
    print(binascii.crc_hqx(b"", crc), binascii.crc_hqx(b"123456789", crc),
          binascii.crc_hqx(b"\x00\xff" * 50, crc))
try:
    binascii.a2b_qp("caf\xe9")
except ValueError as error:
    print("ValueError", error)
