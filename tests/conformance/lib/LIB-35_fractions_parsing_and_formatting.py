# typy-test: LIB-35, CLS-50
# typy-expect: accepted
from fractions import Fraction

print(Fraction("3.1415"), Fraction("-47e-2"), Fraction(" 1_000/3 "), Fraction(2.25), Fraction(10, -8))
print(Fraction(".5"), Fraction("5."), Fraction("+7 / 21"), Fraction("1E3"), Fraction("2.5e-1"))
third = Fraction(1, 3)
print(f"{third:.5f}", f"{third:.3e}", f"{Fraction(1, 2):%}", f"{Fraction(-1234567, 3):,.2f}")
print(f"{third}", f"{Fraction(1, 7):.3g}", f"{Fraction(-1, 8):+.4f}", f"{Fraction(22, 7):12.6F}")
print(f"{Fraction(1, 1000000):g}", f"{Fraction(10**20, 3):.2E}", f"{Fraction(5, 8):_>10.2f}")
for bad in ["1/0", "abc", "1.5/2", "", "1__0", "- 1", "1e", "inf"]:
    try:
        print(Fraction(bad))
    except (ValueError, ZeroDivisionError) as error:
        print(type(error).__name__, error)
for spec in ["d", ".2x"]:
    try:
        print(format(third, spec))
    except ValueError as error:
        print(error)
