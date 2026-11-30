# typy-test: LIB-32
# typy-expect: rejected E0425 at 4:20
# `base64.z85encode` is Python 3.13's, so CPython 3.12 raises `ImportError`.
from base64 import z85encode

print(z85encode(b"abc"))
