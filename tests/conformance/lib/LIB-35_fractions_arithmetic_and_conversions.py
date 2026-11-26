# typy-test: LIB-35, CLS-50
# typy-expect: accepted
import math
from fractions import Fraction
from typing import Any

half = Fraction(1, 2)
third = Fraction("1/3")
print(half, third, repr(half), half + third, half - third, half * third, half / third)
print(half + 1, 1 + half, half * 2, 2 - half, half / 4, 3 / half, half ** 3, half ** -2)
print(half + 0.25, 0.25 + half, half ** 0.5, 2 ** Fraction(3), 2 ** Fraction(-1))
print(Fraction(Fraction(1, 7), 5), Fraction(Fraction(1, 7), Fraction(2, 3)), Fraction(), Fraction(7))
print(float(third), int(Fraction(-7, 2)), round(Fraction(7, 2)), round(Fraction(5, 2)), round(third, 3))
print(math.floor(Fraction(-7, 2)), math.ceil(Fraction(-7, 2)), math.trunc(Fraction(-7, 2)))
print(divmod(Fraction(7, 2), 2), Fraction(7, 2) // 2, Fraction(7, 2) % 2, divmod(7, Fraction(2, 3)))
print(Fraction("3.141592653589793").limit_denominator(10), Fraction(4321, 8765).limit_denominator(10000))
print(half == 0.5, half == Fraction(2, 4), half != third, half < third, third <= half, half > 0.4)
print(hash(half) == hash(0.5), hash(Fraction(3)) == hash(3), hash(Fraction(1, 3)), half.as_integer_ratio())
print(sorted([Fraction(1, 2), Fraction(1, 3), Fraction(3, 4)]), bool(Fraction(0)), abs(Fraction(-1, 2)))
print(half.numerator, half.denominator, half.is_integer(), Fraction(4, 2).is_integer(), -half, +half)
print(Fraction.from_float(0.1), {half: "a"}[Fraction(2, 4)], half.real)
dynamic: Any = Fraction(9, 4)
print(float(dynamic), int(dynamic), round(dynamic), dynamic + 1, dynamic < 3)
try:
    Fraction(1, 0)
except ZeroDivisionError as error:
    print(error)
