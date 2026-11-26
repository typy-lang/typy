# typy-test: LIB-35
# typy-expect: rejected E0432 at 7:12
# A call of an `itertools` class is checked against the overloads typeshed gives it, so a
# bound of `islice` that is no integer is refused where CPython raises `ValueError`.
import itertools

print(list(itertools.islice("abc", "2")))
