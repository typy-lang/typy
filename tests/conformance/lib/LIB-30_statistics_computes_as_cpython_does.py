# typy-test: LIB-30
# typy-expect: accepted
# `statistics` sums exactly, as CPython does, so each result is CPython's: an `int` for
# `int` data whose result is a whole number and a `float` otherwise, for the averages, the
# middle values, the spread, the relations of two variables and `NormalDist`.
import statistics

mixed: list[float | int] = [1, 2.5, 4]
print(statistics.mean([1, 2, 3, 4, 4]), statistics.mean([1, 3]), statistics.mean([1.5, 2.5, 2.0]))
print(statistics.mean(mixed), statistics.fmean([3.5, 4.0, 5.25]), statistics.fmean([1, 2, 3], [3, 2, 1]))
print(statistics.geometric_mean([54, 24, 36]), statistics.harmonic_mean([40, 60]))
print(statistics.harmonic_mean([40, 60], weights=[5, 30]), statistics.harmonic_mean([2.5]))
print(statistics.median([1, 3, 5]), statistics.median([1, 3, 5, 7]), statistics.median(mixed))
print(statistics.median_low([1, 3, 5, 7]), statistics.median_high([1, 3, 5, 7]), statistics.median_low("cab"))
print(statistics.median_grouped([1, 2, 2, 3, 4, 4, 4, 4, 4, 5]), statistics.median_grouped([52, 52, 53, 54], 2))
print(statistics.mode([1, 1, 2, 3, 3, 3, 3, 4]), statistics.mode(["red", "blue", "blue", "red", "red"]))
print(statistics.multimode("aabbbbccddddeeffffgg"), statistics.multimode([1, 2, 3]))
data = [2.75, 1.75, 1.25, 0.25, 0.5, 1.25, 3.5]
print(statistics.variance(data), statistics.pvariance(data), statistics.stdev(data), statistics.pstdev(data))
print(statistics.variance([1, 3, 5]), statistics.variance([1, 2, 3, 4]), statistics.pvariance([1, 2, 3, 4], mu=2))
print(statistics.variance(data, 1.5), statistics.stdev([1.5, 2.5, 2.5, 2.75, 3.25, 4.75]))
print(statistics.pstdev(range(10)), statistics.variance([0.1, 0.2, 0.3, 0.4]), statistics.variance(mixed))
x = [1, 2, 3, 4, 5, 6, 7, 8, 9]
y = [1, 2, 3, 1, 2, 3, 1, 2, 3]
print(statistics.covariance(x, y), statistics.correlation(x, y), statistics.correlation(x, y, method="ranked"))
print(statistics.linear_regression(x, y), statistics.linear_regression([1, 2, 3], [2.0, 4.0, 6.5], proportional=True))
print(statistics.quantiles([105, 129, 87, 86, 111, 111, 89, 81, 108, 92, 110, 100, 75, 105, 103], n=10))
print(statistics.quantiles([1, 2, 3, 4, 5], method="inclusive"), statistics.quantiles([1.0, 2.5, 7.0], n=3))
normal = statistics.NormalDist(100, 15)
print(normal, normal.mean, normal.median, normal.mode, normal.stdev, normal.variance)
# The inverse and the overlap differ in their last digit between CPython's builds, as a
# compiler may build CPython's C code with fused multiply-adds, so they are shown to 12 places.
quartiles = [round(cut, 12) for cut in normal.quantiles()]
print(normal.cdf(130), normal.pdf(100), round(normal.inv_cdf(0.975), 12), normal.zscore(130), quartiles)
overlap = round(normal.overlap(statistics.NormalDist(110, 10)), 12)
print(overlap, normal + 5, 5 + normal, normal - 5, 10 - normal)
print(normal * 2, 2 * normal, normal / 3, -normal, +normal, normal + statistics.NormalDist(5, 20))
print(normal == statistics.NormalDist(100.0, 15.0), hash(normal) == hash(statistics.NormalDist(100, 15)))
print(statistics.NormalDist.from_samples([2.5, 3.25, 5.5, 11.25, 11.75]))
for p in [0.001, 0.01, 0.3, 0.5, 0.9, 0.999, 1e-10, 1 - 1e-10]:
    print(round(statistics.NormalDist().inv_cdf(p), 12))
print(statistics.mean([1.0, float("inf")]), statistics.variance([1.0, float("nan")]))
empty: list[int] = []
try:
    statistics.mean(empty)
except statistics.StatisticsError as error:
    print("StatisticsError", error)
try:
    statistics.variance([1])
except ValueError as error:
    print("ValueError", error)
try:
    statistics.mode(empty)
except statistics.StatisticsError as error:
    print("StatisticsError", error)
try:
    statistics.NormalDist(0, -1)
except statistics.StatisticsError as error:
    print("StatisticsError", error)
