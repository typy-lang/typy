# typy-test: LIB-01
# typy-expect: accepted
# `int` takes the base of a text by keyword as well as by position, as CPython's `int` does.
digits = "ff"
print(int(digits, base=16), int("0x1f", base=0), int("101", 2), int("z", base=36))
try:
    int("9", base=8)
except ValueError as error:
    print("ValueError", error)
