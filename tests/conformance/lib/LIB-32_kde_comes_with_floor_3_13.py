# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.13
# `statistics.kde` and `kde_random` are Python 3.13's: an estimate of the density, or of the
# cumulative distribution, of the data under each kernel, and random values drawn from it.
import statistics

data = [-2.1, -1.3, -0.4, 1.9, 5.1, 6.2]
kernels = ["normal", "gauss", "logistic", "sigmoid", "rectangular", "uniform", "triangular",
           "parabolic", "epanechnikov", "quartic", "biweight", "triweight", "cosine"]
for kernel in kernels:
    pdf = statistics.kde(data, 1.5, kernel)
    cdf = statistics.kde(data, 1.5, kernel, cumulative=True)
    print(kernel, [round(pdf(x), 12) for x in [-3.0, 0.0, 1.9, 7.5]],
          [round(cdf(x), 12) for x in [-9.0, 0.0, 2.5, 9.0]])
counts = [3, 1, 4, 1, 5]
print(round(statistics.kde(counts, 2)(3.0), 12), round(statistics.kde(counts, 1, "cosine")(2.0), 12))
growing = [1.0, 2.0]
estimate = statistics.kde(growing, 1.0, "triangular")
print(round(estimate(1.5), 12))
growing.append(1.5)
print(round(estimate(1.5), 12))
for kernel in kernels:
    rand = statistics.kde_random(data, 1.5, kernel, seed=8675309)
    print(kernel, [round(rand(), 9) for _ in range(3)])


def refused(values: list[float], h: float | int, kernel: str) -> None:
    try:
        statistics.kde(values, h, kernel)
    except statistics.StatisticsError as error:
        print("StatisticsError", error)


empty: list[float] = []
refused(empty, 1.0, "normal")
refused(data, 0, "normal")
refused(data, -1.5, "normal")
refused(data, 1.0, "box")
