# typy-test: LIB-30
# typy-expect: rejected E0206 at 4:1
# `_typy` is private to the standard library, so a program that imports it is refused.
import _typy

print(_typy.clock(0))
