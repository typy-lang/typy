# typy-test: LIB-35
# typy-expect: accepted
# `count`, `cycle` and `repeat` are endless iterators, with CPython's values and `repr`;
# `count` holds `int | float` values when its start and step differ, as CPython gives them.
import itertools

c = itertools.count()
print(next(c), next(c), c, type(c).__name__)
d = itertools.count(1, 0.5)
print(next(d), next(d), next(d), d)
e = itertools.count(2.5)
print(next(e), next(e), e, itertools.count(step=3), itertools.count(5))
print(list(itertools.islice(itertools.count(10, 2), 3)))
print(list(itertools.islice(itertools.cycle("ab"), 5)), list(itertools.cycle("")))
r = itertools.repeat("x", 2)
print(r, list(r), r, itertools.repeat(1), list(itertools.repeat(0, -1)))
total = 0
for step in itertools.count(1):
    total += step
    if step == 4:
        break
print(total)
try:
    itertools.count(0, 1).__next__()
    print(next(itertools.count("a")))
except TypeError as error:
    print("TypeError", error)
