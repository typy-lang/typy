# typy-test: LIB-40
# typy-expect: accepted
# A range gives its `start`, `stop` and `step`, the position of a value with `index`, and
# with `count` 1 for a value it gives and 0 otherwise, and `ValueError` for a value `index`
# does not find, worded as CPython 3.15 words it.
span = range(2, 20, 3)
print(span.start, span.stop, span.step, span.index(8), span.count(8), span.count(9))
falling = range(10, 0, -2)
print(range(5).start, range(5).step, falling.index(4), falling.count(4), falling.stop)
large = range(0, 10**30, 10**20)
print(large.index(10**21), large.count(5), large.step)
try:
    span.index(9)
except ValueError:
    print("ValueError")
