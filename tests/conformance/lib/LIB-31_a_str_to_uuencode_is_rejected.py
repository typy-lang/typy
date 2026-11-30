# typy-test: LIB-31
# typy-expect: rejected E0404 at 6:23
# `b2a_uu` encodes bytes, so CPython raises `TypeError` for a `str`; decoding takes either.
import binascii

print(binascii.b2a_uu("Cat"))
