# typy-test: LIB-32
# typy-expect: rejected E0425 at 6:41
# `strict` of `itertools.batched` is Python 3.13's, so CPython 3.12 raises `TypeError`.
import itertools

print(list(itertools.batched("abcd", 2, strict=True)))
