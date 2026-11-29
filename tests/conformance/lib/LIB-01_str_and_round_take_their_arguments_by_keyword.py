# typy-test: LIB-01
# typy-expect: accepted
# `str` takes its object by keyword, and `round` its number and its digits, in any order.
print(str(object="x"), str(object=b"x"), str(object=5), str(object=2.5))
print(round(number=7.5), round(2.567, ndigits=2), round(ndigits=1, number=2.25))
print(round(number=8.5), round(number=125, ndigits=-1))
