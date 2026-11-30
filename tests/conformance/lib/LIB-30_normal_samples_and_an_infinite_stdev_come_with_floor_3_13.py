# typy-test: LIB-30
# typy-expect: accepted
# typy-python: 3.13
# From Python 3.13, `NormalDist.samples` draws through the inverse of the distribution, so
# a seed gives the same samples, and `stdev` of data with an infinity raises `ValueError`.
# CPython computes the inverse in C, which its compiler may build with fused multiply-adds
# on AArch64, so the last digit of a sample differs between CPython's builds; the samples
# are shown to 12 places.
import statistics

print([round(sample, 12) for sample in statistics.NormalDist(0, 1).samples(3, seed=42)])
print([round(sample, 12) for sample in statistics.NormalDist(10, 2).samples(2, seed="text")])
try:
    statistics.stdev([1.0, float("inf")])
except ValueError as error:
    print("ValueError", error)
