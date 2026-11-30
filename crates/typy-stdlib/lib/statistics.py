"""Basic statistics: averages, middle values, spread and the normal distribution.

Each function computes as CPython's `statistics` module does, so the same data gives the same
result. A sum is exact: each number is a ratio of two integers, as `float.as_integer_ratio`
gives it, and a result is rounded once at the end. A result is an `int` where CPython gives
one, for `int` data whose result is a whole number, and a `float` otherwise, so its type is
`int | float`.
"""

import random
from bisect import bisect_left, bisect_right
from collections.abc import Callable, Iterable, Sequence
from math import acos as _acos
from math import asin as _asin
from math import atan as _atan
from math import cos as _cos
from math import cosh as _cosh
from math import erfc as _erfc
from math import exp as _exp
from math import fabs as _fabs
from math import fsum as _fsum
from math import gcd as _gcd
from math import hypot as _hypot
from math import inf as _inf
from math import isfinite as _isfinite
from math import isinf as _isinf
from math import isnan as _isnan
from math import isqrt as _isqrt
from math import log as _log
from math import nan as _nan
from math import pi as _pi
from math import pow as _pow
from math import sin as _sin
from math import sqrt as _sqrt
from math import sumprod as _sumprod
from math import tan as _tan
from math import tau as _tau
from typing import NamedTuple, Self

__all__ = [
    "NormalDist",
    "StatisticsError",
    "correlation",
    "covariance",
    "fmean",
    "geometric_mean",
    "harmonic_mean",
    "kde",
    "kde_random",
    "linear_regression",
    "mean",
    "median",
    "median_grouped",
    "median_high",
    "median_low",
    "mode",
    "multimode",
    "pstdev",
    "pvariance",
    "quantiles",
    "stdev",
    "variance",
]

_SQRT2PI = _sqrt(_tau)
_SQRT2 = _sqrt(2.0)
# Twice the bits of a float's significand, and three more, which round a square root once.
_SQRT_BIT_WIDTH = 2 * 53 + 3

# A rational number as its numerator and its positive denominator, in lowest terms.
type _Ratio = tuple[int, int]


class StatisticsError(ValueError):
    pass


class LinearRegression(NamedTuple):
    slope: float
    intercept: float


def _ratio(numerator: int, denominator: int) -> _Ratio:
    """Returns the ratio of two integers in lowest terms, its denominator positive."""
    if denominator < 0:
        numerator = -numerator
        denominator = -denominator
    divisor = _gcd(numerator, denominator)
    return (numerator // divisor, denominator // divisor)


def _add(one: _Ratio, other: _Ratio) -> _Ratio:
    return _ratio(one[0] * other[1] + other[0] * one[1], one[1] * other[1])


def _divided(ratio: _Ratio, count: int) -> _Ratio:
    return _ratio(ratio[0], ratio[1] * count)


def _real(value: float | int) -> float:
    """Returns a number as a `float`."""
    if isinstance(value, float):
        return value
    return float(value)


def _minus(value: float | int, other: float | int) -> float | int:
    return value - other


def _plus(value: float | int, other: float | int) -> float | int:
    return value + other


def _less(value: float | int, other: float | int) -> bool:
    return value < other


def _equal(value: float | int, other: float | int) -> bool:
    return value == other


def _interpolated(lower: float | int, upper: float | int, n: int, delta: int) -> float:
    """Returns the point `delta / n` of the way from `lower` to `upper`, as CPython's
    `quantiles` computes it."""
    low = lower * (n - delta)
    high = upper * delta
    total = low + high
    return total / n


def _numbers[T: (int, float, float | int)](data: Iterable[T]) -> list[float | int]:
    """Returns the numbers of `data`, each an `int` or a `float`."""
    numbers: list[float | int] = []
    for value in data:
        numbers.append(value)
    return numbers


def _items[T: (int, float, float | int)](data: Sequence[T]) -> list[float | int]:
    """Returns the numbers of a sequence, each an `int` or a `float`."""
    numbers: list[float | int] = []
    for index in range(len(data)):
        numbers.append(data[index])
    return numbers


def _ordered[T](data: Iterable[T]) -> list[T]:
    """Returns the values in ascending order, equal ones in the order they came, as `sorted`
    gives them; a merge sort, which compares two values of a union as `sorted` does not."""
    values = list(data)
    count = len(values)
    width = 1
    while width < count:
        merged: list[T] = []
        for start in range(0, count, 2 * width):
            middle = min(start + width, count)
            end = min(start + 2 * width, count)
            left = start
            right = middle
            while left < middle and right < end:
                first = values[left]
                second = values[right]
                if second < first:
                    merged.append(second)
                    right += 1
                else:
                    merged.append(first)
                    left += 1
            merged.extend(values[left:middle])
            merged.extend(values[right:end])
        values = merged
        width *= 2
    return values


class _Sum:
    """An exact sum of numbers: a ratio of integers, or the `float` sum of the infinities and
    NaNs when there is one; whether each number was an `int`; and how many there were."""

    def __init__(self) -> None:
        self.integral = True
        self.count = 0
        self.special: float | None = None
        self._partials: dict[int, int] = {}
        self._squares: dict[int, int] = {}

    def add(self, value: float | int) -> None:
        """Adds a number, and its square to the sum of squares."""
        self.count += 1
        if isinstance(value, int):
            self._partials[1] = self._partials.get(1, 0) + value
            self._squares[1] = self._squares.get(1, 0) + value * value
            return
        self.integral = False
        if not _isfinite(value):
            self.special = value if self.special is None else self.special + value
            return
        numerator, denominator = value.as_integer_ratio()
        self._partials[denominator] = self._partials.get(denominator, 0) + numerator
        self._squares[denominator] = self._squares.get(denominator, 0) + numerator * numerator

    def total(self) -> _Ratio:
        """Returns the sum of the finite numbers."""
        result = (0, 1)
        for denominator, numerator in self._partials.items():
            result = _add(result, _ratio(numerator, denominator))
        return result

    def squares(self) -> _Ratio:
        """Returns the sum of the squares of the finite numbers."""
        result = (0, 1)
        for denominator, numerator in self._squares.items():
            result = _add(result, _ratio(numerator, denominator * denominator))
        return result


def _summed(data: Iterable[float | int]) -> _Sum:
    """Returns the exact sum of the numbers of `data`."""
    total = _Sum()
    for value in data:
        total.add(value)
    return total


def _converted(ratio: _Ratio, integral: bool) -> float | int:
    """Returns a ratio as an `int` for `int` data when it is a whole number, and as a
    `float` otherwise."""
    if integral and ratio[1] == 1:
        return ratio[0]
    return ratio[0] / ratio[1]


def _squared_deviations(
    data: Iterable[float | int], centre: float | int | None
) -> tuple[bool, _Ratio, float | None, int]:
    """Returns whether each number was an `int`, the exact sum of the squared deviations of
    the numbers from `centre`, or from their mean when it is `None`, the `float` that stands
    for the sum when there is an infinity or a NaN, and how many numbers there are."""
    if centre is not None:
        deviations = _Sum()
        for value in data:
            deviation = _minus(value, centre)
            deviations.add(deviation * deviation)
        return (deviations.integral, deviations.total(), deviations.special, deviations.count)
    total = _summed(data)
    count = total.count
    if count == 0:
        return (True, (0, 1), None, 0)
    if total.special is not None:
        return (total.integral, (0, 1), total.special, count)
    sum_of_values = total.total()
    sum_of_squares = total.squares()
    spread = _add(
        (count * sum_of_squares[0], sum_of_squares[1]),
        (-sum_of_values[0] * sum_of_values[0], sum_of_values[1] * sum_of_values[1]),
    )
    return (total.integral, _divided(spread, count), None, count)


def _integer_sqrt_of_frac_rto(numerator: int, denominator: int) -> int:
    """Returns the square root of a ratio, rounded to odd."""
    root = _isqrt(numerator // denominator)
    return root | (0 if root * root * denominator == numerator else 1)


def _float_sqrt_of_frac(numerator: int, denominator: int) -> float:
    """Returns the square root of a ratio as a correctly rounded `float`."""
    shift = (numerator.bit_length() - denominator.bit_length() - _SQRT_BIT_WIDTH) // 2
    if shift >= 0:
        root = _integer_sqrt_of_frac_rto(numerator, denominator << 2 * shift) << shift
        return root / 1
    root = _integer_sqrt_of_frac_rto(numerator << -2 * shift, denominator)
    return root / (1 << -shift)


def _sqrtprod(x: float, y: float) -> float:
    """Returns `sqrt(x * y)` computed with improved accuracy and without overflow or
    underflow."""
    h = _sqrt(x * y)
    if not _isfinite(h):
        if _isinf(h) and not _isinf(x) and not _isinf(y):
            scale = 2.0**-512
            return _sqrtprod(scale * x, scale * y) / scale
        return h
    if not h:
        if x and y:
            scale = 2.0**537
            return _sqrtprod(scale * x, scale * y) / scale
        return h
    d = _real(_sumprod((x, h), (y, -h)))
    return h + d / (2.0 * h)


def mean[T: (int, float, float | int)](data: Iterable[T]) -> float | int:
    total = _summed(_numbers(data))
    if total.count < 1:
        raise StatisticsError("mean requires at least one data point")
    if total.special is not None:
        return total.special / total.count
    return _converted(_divided(total.total(), total.count), total.integral)


def fmean[T: (int, float, float | int)](
    data: Iterable[T], weights: Iterable[T] | None = None
) -> float:
    values = _numbers(data)
    if weights is None:
        if not values:
            raise StatisticsError("fmean requires at least one data point")
        return _fsum(values) / len(values)
    weighting = _numbers(weights)
    if len(weighting) != len(values):
        raise StatisticsError("data and weights must be the same length")
    numerator = _real(_sumprod(values, weighting))
    denominator = _fsum(weighting)
    if not denominator:
        raise StatisticsError("sum of weights must be non-zero")
    return numerator / denominator


def geometric_mean[T: (int, float, float | int)](data: Iterable[T]) -> float:
    count = 0
    found_zero = False
    logarithms: list[float] = []
    for value in _numbers(data):
        count += 1
        if isinstance(value, int) and value > 0:
            logarithms.append(_log(value))
        elif isinstance(value, float) and (value > 0.0 or _isnan(value)):
            logarithms.append(_log(value))
        elif value == 0.0:
            found_zero = True
        else:
            raise StatisticsError(f"No negative inputs allowed: {value!r}")
    total = _fsum(logarithms)
    if not count:
        raise StatisticsError("Must have a non-empty dataset")
    if _isnan(total):
        return _nan
    if found_zero:
        return _nan if total == _inf else 0.0
    return _exp(total / count)


def harmonic_mean[T: (int, float, float | int)](
    data: Iterable[T], weights: Iterable[T] | None = None
) -> float | int:
    message = "harmonic mean does not support negative values"
    values = _numbers(data)
    count = len(values)
    if count < 1:
        raise StatisticsError("harmonic_mean requires at least one data point")
    if count == 1 and weights is None:
        only = values[0]
        if only < 0:
            raise StatisticsError(message)
        return only
    weighting: list[float | int] | None = None
    sum_of_weights = (count, 1)
    weights_special: float | None = None
    if weights is not None:
        weighting = _numbers(weights)
        if len(weighting) != count:
            raise StatisticsError("Number of weights does not match data size")
        weight_sum = _Sum()
        for weight in weighting:
            if weight < 0:
                raise StatisticsError(message)
            weight_sum.add(weight)
        sum_of_weights = weight_sum.total()
        weights_special = weight_sum.special
    reciprocals = _Sum()
    for index in range(count):
        value = values[index]
        if value < 0:
            raise StatisticsError(message)
        weight: float | int = 1
        if weighting is not None:
            weight = weighting[index]
        if not weight:
            reciprocals.add(0)
        elif not value:
            return 0
        else:
            reciprocals.add(weight / value)
    return _weighted_harmonic(reciprocals, sum_of_weights, weights_special)


def _weighted_harmonic(
    reciprocals: _Sum, sum_of_weights: _Ratio, weights_special: float | None
) -> float | int:
    """Returns the sum of the weights over the sum of their ratios to the data."""
    special = reciprocals.special
    total = reciprocals.total()
    if special is None and total[0] <= 0:
        raise StatisticsError("Weighted sum must be positive")
    if special is not None and special <= 0:
        raise StatisticsError("Weighted sum must be positive")
    if weights_special is not None:
        if special is not None:
            return weights_special / special
        return weights_special / (total[0] / total[1])
    if special is not None:
        return (sum_of_weights[0] / sum_of_weights[1]) / special
    quotient = _ratio(sum_of_weights[0] * total[1], sum_of_weights[1] * total[0])
    return _converted(quotient, reciprocals.integral)


def median[T: (int, float, float | int)](data: Iterable[T]) -> float | int:
    values = _ordered(_numbers(data))
    count = len(values)
    if count == 0:
        raise StatisticsError("no median for empty data")
    if count % 2 == 1:
        return values[count // 2]
    total = _plus(values[count // 2 - 1], values[count // 2])
    return total / 2


def median_low[T](data: Iterable[T]) -> T:
    values = _ordered(data)
    count = len(values)
    if count == 0:
        raise StatisticsError("no median for empty data")
    if count % 2 == 1:
        return values[count // 2]
    return values[count // 2 - 1]


def median_high[T](data: Iterable[T]) -> T:
    values = _ordered(data)
    count = len(values)
    if count == 0:
        raise StatisticsError("no median for empty data")
    return values[count // 2]


def median_grouped[T: (int, float, float | int)](data: Iterable[T], interval: float | int = 1.0) -> float:
    values = _ordered(_numbers(data))
    count = len(values)
    if not count:
        raise StatisticsError("no median for empty data")
    middle = values[count // 2]
    low = count // 2
    while low > 0 and _equal(values[low - 1], middle):
        low -= 1
    high = count // 2 + 1
    while high < count and _equal(values[high], middle):
        high += 1
    width = _real(interval)
    lower_limit = _real(middle) - width / 2.0
    return lower_limit + width * (count / 2 - low) / (high - low)


def _counts[T](data: Iterable[T]) -> dict[T, int]:
    """Returns how many times each value occurs, in the order each first occurs."""
    counts: dict[T, int] = {}
    for value in data:
        counts[value] = counts.get(value, 0) + 1
    return counts


def mode[T](data: Iterable[T]) -> T:
    counts = _counts(data)
    if not counts:
        raise StatisticsError("no mode for empty data")
    most = max(counts.values())
    for value, count in counts.items():
        if count == most:
            return value
    raise StatisticsError("no mode for empty data")


def multimode[T](data: Iterable[T]) -> list[T]:
    counts = _counts(data)
    if not counts:
        return []
    most = max(counts.values())
    return [value for value, count in counts.items() if count == most]


def variance[T: (int, float, float | int)](
    data: Iterable[T], xbar: float | int | None = None
) -> float | int:
    integral, spread, special, count = _squared_deviations(_numbers(data), xbar)
    if count < 2:
        raise StatisticsError("variance requires at least two data points")
    if special is not None:
        return special / (count - 1)
    return _converted(_divided(spread, count - 1), integral)


def pvariance[T: (int, float, float | int)](
    data: Iterable[T], mu: float | int | None = None
) -> float | int:
    integral, spread, special, count = _squared_deviations(_numbers(data), mu)
    if count < 1:
        raise StatisticsError("pvariance requires at least one data point")
    if special is not None:
        return special / count
    return _converted(_divided(spread, count), integral)


def stdev[T: (int, float, float | int)](data: Iterable[T], xbar: float | int | None = None) -> float:
    _, spread, special, count = _squared_deviations(_numbers(data), xbar)
    if count < 2:
        raise StatisticsError("stdev requires at least two data points")
    if special is not None:
        raise ValueError("inf or nan encountered in data")
    squares = _divided(spread, count - 1)
    return _float_sqrt_of_frac(squares[0], squares[1])


def pstdev[T: (int, float, float | int)](data: Iterable[T], mu: float | int | None = None) -> float:
    _, spread, special, count = _squared_deviations(_numbers(data), mu)
    if count < 1:
        raise StatisticsError("pstdev requires at least one data point")
    if special is not None:
        raise ValueError("inf or nan encountered in data")
    squares = _divided(spread, count)
    return _float_sqrt_of_frac(squares[0], squares[1])


def _deviations(values: list[float | int], centre: float) -> list[float]:
    return [_real(values[index]) - centre for index in range(len(values))]


def covariance[X: (int, float, float | int), Y: (int, float, float | int)](
    x: Sequence[X], y: Sequence[Y], /
) -> float:
    return _covariance(_items(x), _items(y))


def _covariance(x: list[float | int], y: list[float | int]) -> float:
    count = len(x)
    if len(y) != count:
        raise StatisticsError("covariance requires that both inputs have same number of data points")
    if count < 2:
        raise StatisticsError("covariance requires at least two data points")
    xbar = _fsum(x) / count
    ybar = _fsum(y) / count
    products = _real(_sumprod(_deviations(x, xbar), _deviations(y, ybar)))
    return products / (count - 1)


def _rank(data: list[float | int], start: float) -> list[float]:
    """Returns the rank of each value, its position when the values are sorted counted from
    `start`; equal values share the mean of their positions."""
    values = _ordered(data)
    order = _positions(data)
    ranks = [0.0] * len(values)
    position = start - 1
    first = 0
    while first < len(values):
        last = first
        while last + 1 < len(values) and _equal(values[last + 1], values[first]):
            last += 1
        size = last - first + 1
        rank = position + (size + 1) / 2
        for index in range(first, last + 1):
            ranks[order[index]] = rank
        position += size
        first = last + 1
    return ranks


def _positions(data: list[float | int]) -> list[int]:
    """Returns the positions of the values in the order `_ordered` puts the values in."""
    positions = list(range(len(data)))
    count = len(positions)
    width = 1
    while width < count:
        merged: list[int] = []
        for start in range(0, count, 2 * width):
            middle = min(start + width, count)
            end = min(start + 2 * width, count)
            left = start
            right = middle
            while left < middle and right < end:
                if _less(data[positions[right]], data[positions[left]]):
                    merged.append(positions[right])
                    right += 1
                else:
                    merged.append(positions[left])
                    left += 1
            merged.extend(positions[left:middle])
            merged.extend(positions[right:end])
        positions = merged
        width *= 2
    return positions


def correlation[X: (int, float, float | int), Y: (int, float, float | int)](
    x: Sequence[X], y: Sequence[Y], /, *, method: str = "linear"
) -> float:
    return _correlation(_items(x), _items(y), method)


def _correlation(x: list[float | int], y: list[float | int], method: str) -> float:
    count = len(x)
    if len(y) != count:
        raise StatisticsError(
            "correlation requires that both inputs have same number of data points"
        )
    if count < 2:
        raise StatisticsError("correlation requires at least two data points")
    if method not in {"linear", "ranked"}:
        raise ValueError(f"Unknown method: {method!r}")
    if method == "ranked":
        start = (count - 1) / -2
        left = _rank(x, start)
        right = _rank(y, start)
    else:
        left = _deviations(x, _fsum(x) / count)
        right = _deviations(y, _fsum(y) / count)
    sxy = _real(_sumprod(left, right))
    sxx = _real(_sumprod(left, left))
    syy = _real(_sumprod(right, right))
    denominator = _sqrtprod(sxx, syy)
    if not denominator:
        raise StatisticsError("at least one of the inputs is constant")
    return sxy / denominator


def linear_regression[X: (int, float, float | int), Y: (int, float, float | int)](
    regressor: Sequence[X], dependent_variable: Sequence[Y], /, *, proportional: bool = False
) -> LinearRegression:
    return _linear_regression(_items(regressor), _items(dependent_variable), proportional)


def _linear_regression(
    regressor: list[float | int], dependent_variable: list[float | int], proportional: bool
) -> LinearRegression:
    count = len(regressor)
    if len(dependent_variable) != count:
        raise StatisticsError(
            "linear regression requires that both inputs have same number of data points"
        )
    if count < 2:
        raise StatisticsError("linear regression requires at least two data points")
    if proportional:
        sxy = _real(_sumprod(regressor, dependent_variable)) + 0.0
        sxx = _real(_sumprod(regressor, regressor))
        if not sxx:
            raise StatisticsError("x is constant")
        return LinearRegression(slope=sxy / sxx, intercept=0.0)
    xbar = _fsum(regressor) / count
    ybar = _fsum(dependent_variable) / count
    x = _deviations(regressor, xbar)
    y = _deviations(dependent_variable, ybar)
    sxy = _real(_sumprod(x, y)) + 0.0
    sxx = _real(_sumprod(x, x))
    if not sxx:
        raise StatisticsError("x is constant")
    slope = sxy / sxx
    return LinearRegression(slope=slope, intercept=ybar - slope * xbar)


def quantiles[T: (int, float, float | int)](
    data: Iterable[T], *, n: int = 4, method: str = "exclusive"
) -> list[float | int]:
    if n < 1:
        raise StatisticsError("n must be at least 1")
    values = _ordered(_numbers(data))
    count = len(values)
    if count < 2:
        if count == 1:
            return values * (n - 1)
        raise StatisticsError("must have at least one data point")
    result: list[float | int] = []
    if method == "inclusive":
        m = count - 1
        for i in range(1, n):
            j, delta = divmod(i * m, n)
            result.append(_interpolated(values[j], values[j + 1], n, delta))
        return result
    if method == "exclusive":
        m = count + 1
        for i in range(1, n):
            j = i * m // n
            j = 1 if j < 1 else count - 1 if j > count - 1 else j
            delta = i * m - j * n
            result.append(_interpolated(values[j - 1], values[j], n, delta))
        return result
    raise ValueError(f"Unknown method: {method!r}")


def _mean_stdev(data: list[float | int]) -> tuple[float, float]:
    """Returns the mean and the sample standard deviation of the data."""
    total = _summed(data)
    count = total.count
    if count < 2:
        raise StatisticsError("stdev requires at least two data points")
    if total.special is not None:
        return (total.special, total.special / total.special)
    sum_of_values = total.total()
    sum_of_squares = total.squares()
    spread = _add(
        (count * sum_of_squares[0], sum_of_squares[1]),
        (-sum_of_values[0] * sum_of_values[0], sum_of_values[1] * sum_of_values[1]),
    )
    squares = _divided(_divided(spread, count), count - 1)
    centre = _divided(sum_of_values, count)
    return (centre[0] / centre[1], _float_sqrt_of_frac(squares[0], squares[1]))


def _normal_dist_inv_cdf(p: float, mu: float, sigma: float) -> float:
    """Returns the value of the normal distribution below which a share `p` of it lies, by
    Wichura's algorithm AS241."""
    q = p - 0.5
    if _fabs(q) <= 0.425:
        r = 0.180625 - q * q
        num = (
            (
                (
                    (
                        (((2509.0809287301227 * r + 33430.57558358813) * r + 67265.7709270087) * r)
                        + 45921.95393154987
                    )
                    * r
                    + 13731.69376550946
                )
                * r
                + 1971.5909503065513
            )
            * r
            + 133.14166789178438
        ) * r + 3.3871328727963665
        den = (
            (
                (
                    (
                        (((5226.495278852854 * r + 28729.085735721943) * r + 39307.89580009271) * r)
                        + 21213.794301586597
                    )
                    * r
                    + 5394.196021424751
                )
                * r
                + 687.1870074920579
            )
            * r
            + 42.31333070160091
        ) * r + 1.0
        return mu + (num * q / den) * sigma
    r = p if q <= 0.0 else 1.0 - p
    r = _sqrt(-_log(r))
    if r <= 5.0:
        r = r - 1.6
        num = (
            (
                (
                    (
                        (
                            (0.0007745450142783414 * r + 0.022723844989269184) * r
                            + 0.2417807251774506
                        )
                        * r
                        + 1.2704582524523684
                    )
                    * r
                    + 3.6478483247632045
                )
                * r
                + 5.769497221460691
            )
            * r
            + 4.630337846156546
        ) * r + 1.4234371107496835
        den = (
            (
                (
                    (
                        (
                            (1.0507500716444169e-09 * r + 0.0005475938084995345) * r
                            + 0.015198666563616457
                        )
                        * r
                        + 0.14810397642748008
                    )
                    * r
                    + 0.6897673349851
                )
                * r
                + 1.6763848301838038
            )
            * r
            + 2.053191626637759
        ) * r + 1.0
    else:
        r = r - 5.0
        num = (
            (
                (
                    (
                        (
                            (2.0103343992922881e-07 * r + 2.7115555687434876e-05) * r
                            + 0.0012426609473880784
                        )
                        * r
                        + 0.026532189526576124
                    )
                    * r
                    + 0.29656057182850487
                )
                * r
                + 1.7848265399172913
            )
            * r
            + 5.463784911164114
        ) * r + 6.657904643501103
        den = (
            (
                (
                    (
                        (
                            (2.0442631033899397e-15 * r + 1.421511758316446e-07) * r
                            + 1.8463183175100548e-05
                        )
                        * r
                        + 0.0007868691311456133
                    )
                    * r
                    + 0.014875361290850615
                )
                * r
                + 0.1369298809227358
            )
            * r
            + 0.599832206555888
        ) * r + 1.0
    x = num / den
    if q < 0.0:
        x = -x
    return mu + x * sigma


class NormalDist:
    """Normal distribution of a random variable."""

    def __init__(self, mu: float | int = 0.0, sigma: float | int = 1.0) -> None:
        if sigma < 0.0:
            raise StatisticsError("sigma must be non-negative")
        self._mu = _real(mu)
        self._sigma = _real(sigma)

    @classmethod
    def from_samples[T: (int, float, float | int)](cls, data: Iterable[T]) -> Self:
        mu, sigma = _mean_stdev(_numbers(data))
        return cls(mu, sigma)

    def samples(
        self, n: int, *, seed: int | float | str | bytes | bytearray | None = None
    ) -> list[float]:
        generator = None if seed is None else random.Random(seed)
        result: list[float] = []
        for _ in range(n):
            chance = random.random() if generator is None else generator.random()
            result.append(_normal_dist_inv_cdf(chance, self._mu, self._sigma))
        return result

    def pdf(self, x: float | int) -> float:
        sigma = self._sigma
        if not sigma:
            raise StatisticsError("pdf() not defined when sigma is zero")
        z = (x - self._mu) / sigma
        return _exp(-0.5 * z * z) / (_SQRT2PI * sigma)

    def cdf(self, x: float | int) -> float:
        if not self._sigma:
            raise StatisticsError("cdf() not defined when sigma is zero")
        return 0.5 * _erfc((self._mu - x) / (self._sigma * _SQRT2))

    def inv_cdf(self, p: float | int) -> float:
        if p <= 0.0 or p >= 1.0:
            raise StatisticsError("p must be in the range 0.0 < p < 1.0")
        return _normal_dist_inv_cdf(_real(p), self._mu, self._sigma)

    def quantiles(self, n: int = 4) -> list[float]:
        return [self.inv_cdf(i / n) for i in range(1, n)]

    def overlap(self, other: "NormalDist") -> float:
        first = self
        second = other
        if (second._sigma, second._mu) < (first._sigma, first._mu):
            first = other
            second = self
        first_variance = first.variance
        second_variance = second.variance
        if not first_variance or not second_variance:
            raise StatisticsError("overlap() not defined when sigma is zero")
        dv = second_variance - first_variance
        dm = _fabs(second._mu - first._mu)
        if not dv:
            return _erfc(dm / (2.0 * first._sigma * _SQRT2))
        a = first._mu * second_variance - second._mu * first_variance
        b = (
            first._sigma
            * second._sigma
            * _sqrt(dm * dm + dv * _log(second_variance / first_variance))
        )
        x1 = (a + b) / dv
        x2 = (a - b) / dv
        return 1.0 - (
            _fabs(second.cdf(x1) - first.cdf(x1)) + _fabs(second.cdf(x2) - first.cdf(x2))
        )

    def zscore(self, x: float | int) -> float:
        if not self._sigma:
            raise StatisticsError("zscore() not defined when sigma is zero")
        return (x - self._mu) / self._sigma

    @property
    def mean(self) -> float:
        return self._mu

    @property
    def median(self) -> float:
        return self._mu

    @property
    def mode(self) -> float:
        return self._mu

    @property
    def stdev(self) -> float:
        return self._sigma

    @property
    def variance(self) -> float:
        return self._sigma * self._sigma

    def __add__(x1, x2: "NormalDist | float | int") -> "NormalDist":
        if isinstance(x2, NormalDist):
            return NormalDist(x1._mu + x2._mu, _hypot(x1._sigma, x2._sigma))
        return NormalDist(x1._mu + x2, x1._sigma)

    def __sub__(x1, x2: "NormalDist | float | int") -> "NormalDist":
        if isinstance(x2, NormalDist):
            return NormalDist(x1._mu - x2._mu, _hypot(x1._sigma, x2._sigma))
        return NormalDist(x1._mu - x2, x1._sigma)

    def __mul__(x1, x2: float | int) -> "NormalDist":
        return NormalDist(x1._mu * x2, x1._sigma * _fabs(_real(x2)))

    def __truediv__(x1, x2: float | int) -> "NormalDist":
        return NormalDist(x1._mu / x2, x1._sigma / _fabs(_real(x2)))

    def __pos__(x1) -> "NormalDist":
        return NormalDist(x1._mu, x1._sigma)

    def __neg__(x1) -> "NormalDist":
        return NormalDist(-x1._mu, x1._sigma)

    def __radd__(x1, x2: float | int) -> "NormalDist":
        return NormalDist(x1._mu + x2, x1._sigma)

    def __rsub__(x1, x2: float | int) -> "NormalDist":
        return -(x1 - x2)

    def __rmul__(x1, x2: float | int) -> "NormalDist":
        return NormalDist(x1._mu * x2, x1._sigma * _fabs(_real(x2)))

    def __eq__(x1, x2: object) -> bool:
        if not isinstance(x2, NormalDist):
            return False
        return x1._mu == x2._mu and x1._sigma == x2._sigma

    def __hash__(self) -> int:
        return hash((self._mu, self._sigma))

    def __repr__(self) -> str:
        return f"{type(self).__name__}(mu={self._mu!r}, sigma={self._sigma!r})"


# Kernel density estimation, Python 3.13's, which a program reads from that floor (LIB-32).
# Each kernel gives its density, its cumulative distribution and the inverse of that, and the
# half-width of its support, `None` for a kernel that is not zero anywhere. `_pow` takes a
# fractional power of a base that is never negative, as `**` does.


def _normal_pdf(t: float) -> float:
    return _exp(-1 / 2 * t * t) / _SQRT2PI


def _normal_cdf(t: float) -> float:
    return 1 / 2 * _erfc(t / -_SQRT2)


def _normal_invcdf(p: float) -> float:
    return _normal_dist_inv_cdf(p, 0.0, 1.0)


def _logistic_pdf(t: float) -> float:
    return 1 / 2 / (1.0 + _cosh(t))


def _logistic_cdf(t: float) -> float:
    return 1.0 - 1.0 / (_exp(t) + 1.0)


def _logistic_invcdf(p: float) -> float:
    return _log(p / (1.0 - p))


def _sigmoid_pdf(t: float) -> float:
    return 1 / _pi / _cosh(t)


def _sigmoid_cdf(t: float) -> float:
    return 2 / _pi * _atan(_exp(t))


def _sigmoid_invcdf(p: float) -> float:
    return _log(_tan(p * (_pi / 2)))


def _rectangular_pdf(t: float) -> float:
    return 1 / 2


def _rectangular_cdf(t: float) -> float:
    return 1 / 2 * t + 1 / 2


def _rectangular_invcdf(p: float) -> float:
    return 2.0 * p - 1.0


def _triangular_pdf(t: float) -> float:
    return 1.0 - abs(t)


def _triangular_cdf(t: float) -> float:
    return t * t * (1 / 2 if t < 0.0 else -1 / 2) + t + 1 / 2


def _triangular_invcdf(p: float) -> float:
    return _sqrt(2.0 * p) - 1.0 if p < 1 / 2 else 1.0 - _sqrt(2.0 - 2.0 * p)


def _parabolic_pdf(t: float) -> float:
    return 3 / 4 * (1.0 - t * t)


def _parabolic_cdf(t: float) -> float:
    return _real(_sumprod((-1 / 4, 3 / 4, 1 / 2), (t**3, t, 1.0)))


def _parabolic_invcdf(p: float) -> float:
    return 2.0 * _cos((_acos(2.0 * p - 1.0) + _pi) / 3.0)


def _newton_raphson(
    estimate: Callable[[float], float],
    f: Callable[[float], float],
    f_prime: Callable[[float], float],
    tolerance: float = 1e-12,
) -> Callable[[float], float]:
    """Returns the inverse of `f`, found from `estimate` by Newton's method."""

    def f_inv(y: float) -> float:
        x = estimate(y)
        while abs(diff := f(x) - y) > tolerance:
            x -= diff / f_prime(x)
        return x

    return f_inv


def _quartic_invcdf_estimate(p: float) -> float:
    sign, p = (1.0, p) if p <= 1 / 2 else (-1.0, 1.0 - p)
    if p < 0.0106:
        return (_pow(2.0 * p, 0.3838) - 1.0) * sign
    x = _pow(2.0 * p, 0.4258865685331) - 1.0
    if p < 0.499:
        x += 0.026818732 * _sin(7.101753784 * p + 2.73230839482953)
    return x * sign


def _quartic_pdf(t: float) -> float:
    return 15 / 16 * (1.0 - t * t) ** 2


def _quartic_cdf(t: float) -> float:
    return _real(_sumprod((3 / 16, -5 / 8, 15 / 16, 1 / 2), (t**5, t**3, t, 1.0)))


def _triweight_invcdf_estimate(p: float) -> float:
    sign, p = (1.0, p) if p <= 1 / 2 else (-1.0, 1.0 - p)
    x = _pow(2.0 * p, 0.3400218741872791) - 1.0
    if 0.00001 < p < 0.499:
        x -= 0.033 * _sin(1.07 * _tau * (p - 0.035))
    return x * sign


def _triweight_pdf(t: float) -> float:
    return 35 / 32 * (1.0 - t * t) ** 3


def _triweight_cdf(t: float) -> float:
    return _real(_sumprod((-5 / 32, 21 / 32, -35 / 32, 35 / 32, 1 / 2), (t**7, t**5, t**3, t, 1.0)))


def _cosine_pdf(t: float) -> float:
    return _pi / 4 * _cos(_pi / 2 * t)


def _cosine_cdf(t: float) -> float:
    return 1 / 2 * _sin(_pi / 2 * t) + 1 / 2


def _cosine_invcdf(p: float) -> float:
    return 2.0 * _asin(2.0 * p - 1.0) / _pi


type _Kernel = tuple[
    Callable[[float], float], Callable[[float], float], Callable[[float], float], float | None
]

_QUARTIC: _Kernel = (
    _quartic_pdf,
    _quartic_cdf,
    _newton_raphson(_quartic_invcdf_estimate, _quartic_cdf, _quartic_pdf),
    1.0,
)
_TRIWEIGHT: _Kernel = (
    _triweight_pdf,
    _triweight_cdf,
    _newton_raphson(_triweight_invcdf_estimate, _triweight_cdf, _triweight_pdf),
    1.0,
)
_NORMAL: _Kernel = (_normal_pdf, _normal_cdf, _normal_invcdf, None)
_RECTANGULAR: _Kernel = (_rectangular_pdf, _rectangular_cdf, _rectangular_invcdf, 1.0)
_PARABOLIC: _Kernel = (_parabolic_pdf, _parabolic_cdf, _parabolic_invcdf, 1.0)
_KERNELS: dict[str, _Kernel] = {
    "normal": _NORMAL,
    "gauss": _NORMAL,
    "logistic": (_logistic_pdf, _logistic_cdf, _logistic_invcdf, None),
    "sigmoid": (_sigmoid_pdf, _sigmoid_cdf, _sigmoid_invcdf, None),
    "rectangular": _RECTANGULAR,
    "uniform": _RECTANGULAR,
    "triangular": (_triangular_pdf, _triangular_cdf, _triangular_invcdf, 1.0),
    "parabolic": _PARABOLIC,
    "epanechnikov": _PARABOLIC,
    "quartic": _QUARTIC,
    "biweight": _QUARTIC,
    "triweight": _TRIWEIGHT,
    "cosine": (_cosine_pdf, _cosine_cdf, _cosine_invcdf, 1.0),
}


def _kernel(data_length: int, h: float | int, kernel: str) -> _Kernel:
    """Returns the kernel `kernel` names, after checking the data and the bandwidth."""
    if not data_length:
        raise StatisticsError("Empty data sequence")
    if h <= 0.0:
        raise StatisticsError(f"Bandwidth h must be positive, not {h=!r}")
    spec = _KERNELS.get(kernel)
    if spec is None:
        raise StatisticsError(f"Unknown kernel name: {kernel!r}")
    return spec


def kde[T: (int, float, float | int)](
    data: Sequence[T], h: float | int, kernel: str = "normal", *, cumulative: bool = False
) -> Callable[[float], float]:
    """Kernel Density Estimation:  Create a continuous probability density
    function or cumulative distribution function from discrete samples.

    The basic idea is to smooth the data using a kernel function
    to help draw inferences about a population from a sample.
    """
    K, W, _, support = _kernel(len(data), h, kernel)
    width = float(h)
    if support is None:
        return _spread_estimate(data, width, (K, W), cumulative)
    return _supported_estimate(data, (width, width * support), (K, W), cumulative)


def _length[T: (int, float, float | int)](data: Sequence[T]) -> int:
    """Returns the number of values of `data`, read where an estimate holds it."""
    return len(data)


def _floats[T: (int, float, float | int)](data: Sequence[T]) -> list[float]:
    """Returns the values of `data` in ascending order, each a `float`."""
    return [_real(value) for value in _ordered(_items(data))]


def _kernel_sum[T: (int, float, float | int)](
    data: Sequence[T], x: float, h: float, kernel: Callable[[float], float]
) -> float:
    """Returns the sum of `kernel` over the distance of `x` from each value of `data`."""
    return sum((kernel((x - _real(x_i)) / h) for x_i in data), 0.0)


def _spread_estimate[T: (int, float, float | int)](
    data: Sequence[T],
    h: float,
    kernel: tuple[Callable[[float], float], Callable[[float], float]],
    cumulative: bool,
) -> Callable[[float], float]:
    """Returns the estimate of a kernel that is not zero anywhere, which reads every
    value of `data` as it is when it is called."""
    K, W = kernel

    def pdf(x: float) -> float:
        return _kernel_sum(data, x, h, K) / (_length(data) * h)

    def cdf(x: float) -> float:
        return _kernel_sum(data, x, h, W) / _length(data)

    return cdf if cumulative else pdf


def _supported_estimate[T: (int, float, float | int)](
    data: Sequence[T],
    widths: tuple[float, float],
    kernel: tuple[Callable[[float], float], Callable[[float], float]],
    cumulative: bool,
) -> Callable[[float], float]:
    """Returns the estimate of a kernel of bounded support, which sorts `data` again when
    its length changed since it last did, as CPython's does."""
    K, W = kernel
    h, bandwidth = widths
    n = _length(data)
    sample = _floats(data)

    def pdf(x: float) -> float:
        nonlocal n, sample
        if _length(data) != n:
            sample = _floats(data)
            n = _length(data)
        i = bisect_left(sample, x - bandwidth)
        j = bisect_right(sample, x + bandwidth)
        supported = sample[i:j]
        return sum((K((x - x_i) / h) for x_i in supported), 0.0) / (n * h)

    def cdf(x: float) -> float:
        nonlocal n, sample
        if _length(data) != n:
            sample = _floats(data)
            n = _length(data)
        i = bisect_left(sample, x - bandwidth)
        j = bisect_right(sample, x + bandwidth)
        supported = sample[i:j]
        return sum((W((x - x_i) / h) for x_i in supported), float(i)) / n

    return cdf if cumulative else pdf


def kde_random[T: (int, float, float | int)](
    data: Sequence[T],
    h: float | int,
    kernel: str = "normal",
    *,
    seed: int | float | str | bytes | bytearray | None = None,
) -> Callable[[], float]:
    """Return a function that makes a random selection from the estimated
    probability density function created by kde(data, h, kernel).
    """
    invcdf = _kernel(len(data), h, kernel)[2]
    width = float(h)
    generator = random.Random(seed)

    def rand() -> float:
        return _real(generator.choice(data)) + width * invcdf(generator.random())

    return rand
