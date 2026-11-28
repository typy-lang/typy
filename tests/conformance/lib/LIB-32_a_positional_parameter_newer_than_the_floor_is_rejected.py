# typy-test: LIB-32
# typy-expect: rejected E0425 at 7:54
# `newline` of `Path.read_text` is Python 3.13's, given here by position, so CPython 3.12
# raises `TypeError`.
import pathlib

print(pathlib.Path("data.txt").read_text(None, None, ""))
