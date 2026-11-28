# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.13
# `strict` of `itertools.batched`, `os.path.isdevdrive` and `re.PatternError` are Python
# 3.13's: a strict batch raises for a last batch that is short, and ends the iterator.
import itertools
import os.path
import re

print(list(itertools.batched("abcd", 2, strict=True)), list(itertools.batched("", 2, strict=True)))
batches = itertools.batched("abcde", 2, strict=True)
print(next(batches), next(batches))
try:
    next(batches)
except ValueError as error:
    print("ValueError", error)
print(next(batches, ("done",)))
print(os.path.isdevdrive("."), os.path.isdevdrive(b"."))
try:
    re.compile("(")
except re.PatternError as error:
    print(type(error).__name__, error, re.error is re.PatternError)
