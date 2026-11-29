# typy-test: EXC-08
# typy-expect: accepted
# The OverflowError of a float power too large holds the errno and the text of the C library's
# ERANGE as two arguments, as CPython's does.
def base() -> float:
    return 2.0


try:
    print(base() ** 10000)
except OverflowError as error:
    print(repr(error), error.args, str(error), len(error.args))
print(base() ** -10000)
