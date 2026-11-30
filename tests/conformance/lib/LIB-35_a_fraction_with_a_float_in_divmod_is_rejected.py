# typy-test: LIB-35
# typy-expect: rejected E0401 at 7:14
# `divmod` of a fraction and a float gives a pair of floats, which TyPy cannot tell from the
# pair of an `int` and a fraction when the program runs, so it takes an `int` or a fraction.
from fractions import Fraction

print(divmod(Fraction(7, 2), 2.0))
