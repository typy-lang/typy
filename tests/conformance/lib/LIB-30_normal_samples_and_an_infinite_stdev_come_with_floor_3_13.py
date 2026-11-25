# typy-test: LIB-30
# typy-expect: accepted
# typy-python: 3.13
# From Python 3.13, `NormalDist.samples` draws through the inverse of the distribution, so
# a seed gives the same samples, and `stdev` of data with an infinity raises `ValueError`.
import statistics

print(statistics.NormalDist(0, 1).samples(3, seed=42))
print(statistics.NormalDist(10, 2).samples(2, seed="text"))
try:
    statistics.stdev([1.0, float("inf")])
except ValueError as error:
    print("ValueError", error)
