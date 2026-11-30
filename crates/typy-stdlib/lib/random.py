"""Random variable generators.

The generator is CPython's Mersenne Twister, seeded as CPython seeds it, so a seed gives the
numbers CPython gives; each distribution is CPython's algorithm. The system's randomness and
the SHA-512 digest of a text seed come from the private module `_typy`.
"""

import copy as _copy
from bisect import bisect as _bisect
from collections.abc import Iterable, MutableSequence, Sequence
from math import acos as _acos
from math import ceil as _ceil
from math import cos as _cos
from math import e as _e
from math import exp as _exp
from math import fabs as _fabs
from math import floor as _floor
from math import isfinite as _isfinite
from math import lgamma as _lgamma
from math import log as _log
from math import log2 as _log2
from math import pi as _pi
from math import pow as _pow
from math import sin as _sin
from math import sqrt as _sqrt
from math import tau as _TWOPI
from typing import Any

import _typy

__all__ = [
    "Random",
    "SystemRandom",
    "betavariate",
    "binomialvariate",
    "choice",
    "choices",
    "expovariate",
    "gammavariate",
    "gauss",
    "getrandbits",
    "getstate",
    "lognormvariate",
    "normalvariate",
    "paretovariate",
    "randbytes",
    "randint",
    "random",
    "randrange",
    "sample",
    "seed",
    "setstate",
    "shuffle",
    "triangular",
    "uniform",
    "vonmisesvariate",
    "weibullvariate",
]

_NV_MAGICCONST = 4 * _exp(-0.5) / _sqrt(2.0)
_LOG4 = _log(4.0)
_SG_MAGICCONST = 1.0 + _log(4.5)
_BPF = 53
_RECIP_BPF = 2.0**-_BPF

# The Mersenne Twister of CPython's `_random` module: 624 words of 32 bits.
_N = 624
_M = 397
_MATRIX_A = 0x9908B0DF
_UPPER = 0x80000000
_LOWER = 0x7FFFFFFF
_MASK = 0xFFFFFFFF


def _real(value: float | int) -> float:
    """Returns a number as a `float`, as CPython's arithmetic reads an `int` with a `float`."""
    if isinstance(value, float):
        return value
    return float(value)


def _floats(values: Sequence[float] | Sequence[int]) -> list[float]:
    """Returns numbers as `float`s."""
    return [_real(values[index]) for index in range(len(values))]


def _cumulative(weights: Sequence[float] | Sequence[int]) -> list[float]:
    """Returns the running totals of `weights`, as `itertools.accumulate` gives them."""
    running = 0.0
    totals: list[float] = []
    for weight in _floats(weights):
        running += weight
        totals.append(running)
    return totals


class Random:
    """Random number generator base class, the Mersenne Twister of CPython."""

    VERSION = 3

    def __init__(self, x: int | float | str | bytes | bytearray | None = None) -> None:
        self._state: list[int] = [0] * _N
        self._index = _N
        self.gauss_next: float | None = None
        self.seed(x)

    def _init_genrand(self, value: int) -> None:
        state = self._state
        state[0] = value & _MASK
        for index in range(1, _N):
            previous = state[index - 1]
            state[index] = (1812433253 * (previous ^ (previous >> 30)) + index) & _MASK
        self._index = _N

    def _init_by_array(self, key: list[int]) -> None:
        self._init_genrand(19650218)
        state = self._state
        index = 1
        position = 0
        for _ in range(max(_N, len(key))):
            previous = state[index - 1]
            state[index] = (
                (state[index] ^ ((previous ^ (previous >> 30)) * 1664525))
                + key[position]
                + position
            ) & _MASK
            index += 1
            position += 1
            if index >= _N:
                state[0] = state[_N - 1]
                index = 1
            if position >= len(key):
                position = 0
        for _ in range(_N - 1):
            previous = state[index - 1]
            state[index] = (
                (state[index] ^ ((previous ^ (previous >> 30)) * 1566083941)) - index
            ) & _MASK
            index += 1
            if index >= _N:
                state[0] = state[_N - 1]
                index = 1
        state[0] = 0x80000000

    def _next_word(self) -> int:
        state = self._state
        if self._index >= _N:
            for index in range(_N):
                word = (state[index] & _UPPER) | (state[(index + 1) % _N] & _LOWER)
                state[index] = state[(index + _M) % _N] ^ (word >> 1)
                if word & 1:
                    state[index] ^= _MATRIX_A
            self._index = 0
        word = state[self._index]
        self._index += 1
        word ^= word >> 11
        word ^= (word << 7) & 0x9D2C5680
        word ^= (word << 15) & 0xEFC60000
        word ^= word >> 18
        return word

    def _seed_from(self, value: int) -> None:
        """Seeds the generator from the absolute value of an integer, as CPython does."""
        number = abs(value)
        key: list[int] = []
        while number:
            key.append(number & _MASK)
            number >>= 32
        if not key:
            key.append(0)
        self._init_by_array(key)

    def seed(
        self, a: int | float | str | bytes | bytearray | None = None, version: int = 2
    ) -> None:
        if a is None:
            entropy = _typy.urandom(_N * 4)
            key = [
                int.from_bytes(entropy[index : index + 4], "little")
                for index in range(0, _N * 4, 4)
            ]
            self._init_by_array(key)
        elif isinstance(a, int):
            self._seed_from(a)
        elif isinstance(a, float):
            self._seed_from(hash(a) % 2**64)
        elif version == 1 and isinstance(a, (str, bytes)):
            text = a.decode("latin-1") if isinstance(a, bytes) else a
            x = ord(text[0]) << 7 if text else 0
            for character in text:
                x = ((1000003 * x) ^ ord(character)) & 0xFFFFFFFFFFFFFFFF
            x ^= len(text)
            self._seed_from(-2 if x == -1 else x)
        else:
            # A text seed of any other version is read as version 2 reads it.
            if isinstance(a, str):
                data = a.encode()
            elif isinstance(a, bytes):
                data = a
            else:
                data = bytes(a)
            self._seed_from(int.from_bytes(data + _typy.sha512(data)))
        self.gauss_next = None

    def __copy__(self) -> "Random":
        # CPython makes a copy from the generator's state, so a copy has a state of its own,
        # which its deep copy has too.
        return _copy.deepcopy(self)

    def getstate(self) -> tuple[Any, ...]:
        internal: tuple[int, ...] = tuple(self._state + [self._index])
        return (self.VERSION, internal, self.gauss_next)

    def setstate(self, state: tuple[Any, ...]) -> None:
        version = state[0]
        if version != 3 and version != 2:
            raise ValueError(
                f"state with version {version} passed to Random.setstate() of version "
                f"{self.VERSION}"
            )
        internal: tuple[int, ...] = state[1]
        if len(internal) != _N + 1:
            raise ValueError("state vector is the wrong size")
        index = internal[_N]
        if not 0 <= index <= _N:
            raise ValueError("invalid state")
        self._state = [word % 2**32 for word in internal[:_N]]
        self._index = index
        self.gauss_next = state[2]

    def random(self) -> float:
        high = self._next_word() >> 5
        low = self._next_word() >> 6
        return (high * 67108864.0 + low) * (1.0 / 9007199254740992.0)

    def getrandbits(self, k: int, /) -> int:
        if k < 0:
            raise ValueError("number of bits must be non-negative")
        if k <= 32:
            return self._next_word() >> (32 - k) if k else 0
        result = 0
        shift = 0
        while k > 0:
            word = self._next_word()
            if k < 32:
                word >>= 32 - k
            result |= word << shift
            shift += 32
            k -= 32
        return result

    def _randbelow(self, n: int) -> int:
        k = n.bit_length()
        r = self.getrandbits(k)
        while r >= n:
            r = self.getrandbits(k)
        return r

    def randbytes(self, n: int) -> bytes:
        return self.getrandbits(n * 8).to_bytes(n, "little")

    def randrange(self, start: int, stop: int | None = None, step: int = 1) -> int:
        if stop is None:
            if step != 1:
                raise TypeError("Missing a non-None stop argument")
            if start > 0:
                return self._randbelow(start)
            raise ValueError("empty range for randrange()")
        width = stop - start
        if step == 1:
            if width > 0:
                return start + self._randbelow(width)
            raise ValueError(f"empty range in randrange({start}, {stop})")
        if step > 0:
            n = (width + step - 1) // step
        elif step < 0:
            n = (width + step + 1) // step
        else:
            raise ValueError("zero step for randrange()")
        if n <= 0:
            raise ValueError(f"empty range in randrange({start}, {stop}, {step})")
        return start + step * self._randbelow(n)

    def randint(self, a: int, b: int) -> int:
        if b < a:
            raise ValueError(f"empty range in randint({a}, {b})")
        return a + self._randbelow(b - a + 1)

    def choice[T](self, seq: Sequence[T]) -> T:
        if not len(seq):
            raise IndexError("Cannot choose from an empty sequence")
        return seq[self._randbelow(len(seq))]

    def shuffle[T](self, x: MutableSequence[T]) -> None:
        for i in range(len(x) - 1, 0, -1):
            j = self._randbelow(i + 1)
            x[i], x[j] = x[j], x[i]

    def sample[T](
        self, population: Sequence[T], k: int, *, counts: Iterable[int] | None = None
    ) -> list[T]:
        n = len(population)
        if counts is not None:
            cum_counts: list[int] = []
            running = 0
            for count in counts:
                running += count
                cum_counts.append(running)
            if len(cum_counts) != n:
                raise ValueError("The number of counts does not match the population")
            total = cum_counts.pop() if cum_counts else 0
            if total < 0:
                raise ValueError("Counts must be non-negative")
            selections = self.sample(range(total), k=k)
            return [population[_bisect(cum_counts, s)] for s in selections]
        if not 0 <= k <= n:
            raise ValueError("Sample larger than population or is negative")
        result: list[T] = []
        setsize = 21
        if k > 5:
            setsize += 1 << (2 * _ceil(_log(k * 3, 4)))
        if n <= setsize:
            pool = list(population)
            for i in range(k):
                j = self._randbelow(n - i)
                result.append(pool[j])
                pool[j] = pool[n - i - 1]
        else:
            selected: set[int] = set()
            for _ in range(k):
                j = self._randbelow(n)
                while j in selected:
                    j = self._randbelow(n)
                selected.add(j)
                result.append(population[j])
        return result

    def choices[T](
        self,
        population: Sequence[T],
        weights: Sequence[float] | Sequence[int] | None = None,
        *,
        cum_weights: Sequence[float] | Sequence[int] | None = None,
        k: int = 1,
    ) -> list[T]:
        n = len(population)
        if cum_weights is None:
            if weights is None:
                size = n + 0.0
                return [population[_floor(self.random() * size)] for _ in range(k)]
            cumulative = _cumulative(weights)
        elif weights is not None:
            raise TypeError("Cannot specify both weights and cumulative weights")
        else:
            cumulative = _floats(cum_weights)
        if len(cumulative) != n:
            raise ValueError("The number of weights does not match the population")
        total = cumulative[-1] + 0.0
        if total <= 0.0:
            raise ValueError("Total of weights must be greater than zero")
        if not _isfinite(total):
            raise ValueError("Total of weights must be finite")
        hi = n - 1
        return [
            population[_bisect(cumulative, self.random() * total, 0, hi)] for _ in range(k)
        ]

    def uniform(self, a: float | int, b: float | int) -> float:
        low = _real(a)
        return low + (_real(b) - low) * self.random()

    def triangular(
        self, low: float | int = 0.0, high: float | int = 1.0, mode: float | int | None = None
    ) -> float:
        u = self.random()
        bottom = _real(low)
        top = _real(high)
        try:
            c = 0.5 if mode is None else (_real(mode) - bottom) / (top - bottom)
        except ZeroDivisionError:
            return bottom
        if u > c:
            u = 1.0 - u
            c = 1.0 - c
            bottom, top = top, bottom
        return bottom + (top - bottom) * _sqrt(u * c)

    def normalvariate(self, mu: float | int = 0.0, sigma: float | int = 1.0) -> float:
        mu_value = _real(mu)
        sigma_value = _real(sigma)
        while True:
            u1 = self.random()
            u2 = 1.0 - self.random()
            z = _NV_MAGICCONST * (u1 - 0.5) / u2
            zz = z * z / 4.0
            if zz <= -_log(u2):
                break
        return mu_value + z * sigma_value

    def gauss(self, mu: float | int = 0.0, sigma: float | int = 1.0) -> float:
        mu_value = _real(mu)
        sigma_value = _real(sigma)
        z = self.gauss_next
        self.gauss_next = None
        if z is None:
            x2pi = self.random() * _TWOPI
            g2rad = _sqrt(-2.0 * _log(1.0 - self.random()))
            z = _cos(x2pi) * g2rad
            self.gauss_next = _sin(x2pi) * g2rad
        return mu_value + z * sigma_value

    def lognormvariate(self, mu: float | int, sigma: float | int) -> float:
        mu_value = _real(mu)
        sigma_value = _real(sigma)
        return _exp(self.normalvariate(mu_value, sigma_value))

    def expovariate(self, lambd: float | int = 1.0) -> float:
        lambd_value = _real(lambd)
        return -_log(1.0 - self.random()) / lambd_value

    def vonmisesvariate(self, mu: float | int, kappa: float | int) -> float:
        mu_value = _real(mu)
        kappa_value = _real(kappa)
        if kappa_value <= 1e-6:
            return _TWOPI * self.random()
        s = 0.5 / kappa_value
        r = s + _sqrt(1.0 + s * s)
        while True:
            u1 = self.random()
            z = _cos(_pi * u1)
            d = z / (r + z)
            u2 = self.random()
            if u2 < 1.0 - d * d or u2 <= (1.0 - d) * _exp(d):
                break
        q = 1.0 / r
        f = (q + z) / (1.0 + q * z)
        u3 = self.random()
        if u3 > 0.5:
            return (mu_value + _acos(f)) % _TWOPI
        return (mu_value - _acos(f)) % _TWOPI

    def gammavariate(self, alpha: float | int, beta: float | int) -> float:
        alpha_value = _real(alpha)
        beta_value = _real(beta)
        if alpha_value <= 0.0 or beta_value <= 0.0:
            raise ValueError("gammavariate: alpha_value and beta_value must be > 0.0")
        if alpha_value > 1.0:
            ainv = _sqrt(2.0 * alpha_value - 1.0)
            bbb = alpha_value - _LOG4
            ccc = alpha_value + ainv
            while True:
                u1 = self.random()
                if not 1e-7 < u1 < 0.9999999:
                    continue
                u2 = 1.0 - self.random()
                v = _log(u1 / (1.0 - u1)) / ainv
                x = alpha_value * _exp(v)
                z = u1 * u1 * u2
                r = bbb + ccc * v - x
                if r + _SG_MAGICCONST - 4.5 * z >= 0.0 or r >= _log(z):
                    return x * beta_value
        if alpha_value == 1.0:
            return -_log(1.0 - self.random()) * beta_value
        while True:
            u = self.random()
            b = (_e + alpha_value) / _e
            p = b * u
            if p <= 1.0:
                x = _pow(p, 1.0 / alpha_value)
            else:
                x = -_log((b - p) / alpha_value)
            u1 = self.random()
            if p > 1.0:
                if u1 <= _pow(x, alpha_value - 1.0):
                    break
            elif u1 <= _exp(-x):
                break
        return x * beta_value

    def betavariate(self, alpha: float | int, beta: float | int) -> float:
        alpha_value = _real(alpha)
        beta_value = _real(beta)
        y = self.gammavariate(alpha_value, 1.0)
        if y:
            return y / (y + self.gammavariate(beta_value, 1.0))
        return 0.0

    def paretovariate(self, alpha: float | int) -> float:
        alpha_value = _real(alpha)
        u = 1.0 - self.random()
        return _pow(u, -1.0 / alpha_value)

    def weibullvariate(self, alpha: float | int, beta: float | int) -> float:
        alpha_value = _real(alpha)
        beta_value = _real(beta)
        u = 1.0 - self.random()
        return alpha_value * _pow(-_log(u), 1.0 / beta_value)

    def binomialvariate(self, n: int = 1, p: float | int = 0.5) -> int:
        probability = _real(p)
        if n < 0:
            raise ValueError("n must be non-negative")
        if probability <= 0.0 or probability >= 1.0:
            if probability == 0.0:
                return 0
            if probability == 1.0:
                return n
            raise ValueError("probability must be in the range 0.0 <= probability <= 1.0")
        if n == 1:
            return 1 if self.random() < probability else 0
        if probability > 0.5:
            return n - self.binomialvariate(n, 1.0 - probability)
        if n * probability < 10.0:
            x = 0
            y = 0
            c = _log2(1.0 - probability)
            if not c:
                return x
            while True:
                drawn = self.random()
                if drawn == 0.0:
                    continue
                y += _floor(_log2(drawn) / c) + 1
                if y > n:
                    return x
                x += 1
        setup_complete = False
        spq = _sqrt(n * probability * (1.0 - probability))
        b = 1.15 + 2.53 * spq
        a = -0.0873 + 0.0248 * b + 0.01 * probability
        c = n * probability + 0.5
        vr = 0.92 - 4.2 / b
        alpha = 0.0
        lpq = 0.0
        m = 0
        h = 0.0
        while True:
            u = self.random()
            u -= 0.5
            us = 0.5 - _fabs(u)
            if us == 0.0:
                continue
            k = _floor((2.0 * a / us + b) * u + c)
            if k < 0 or k > n:
                continue
            v = self.random()
            if us >= 0.07 and v <= vr:
                return k
            if not setup_complete:
                alpha = (2.83 + 5.1 / b) * spq
                lpq = _log(probability / (1.0 - probability))
                m = _floor((n + 1) * probability)
                h = _lgamma(m + 1) + _lgamma(n - m + 1)
                setup_complete = True
            v *= alpha / (a / (us * us) + b)
            if _log(v) <= h - _lgamma(k + 1) - _lgamma(n - k + 1) + (k - m) * lpq:
                return k


class SystemRandom(Random):
    """Alternate random number generator using the system's randomness, which has no state
    to save or restore."""

    def random(self) -> float:
        return (int.from_bytes(_typy.urandom(7)) >> 3) * _RECIP_BPF

    def getrandbits(self, k: int, /) -> int:
        if k < 0:
            raise ValueError("number of bits must be non-negative")
        numbytes = (k + 7) // 8
        x = int.from_bytes(_typy.urandom(numbytes))
        return x >> (numbytes * 8 - k)

    def randbytes(self, n: int) -> bytes:
        return _typy.urandom(n)

    def seed(
        self, a: int | float | str | bytes | bytearray | None = None, version: int = 2
    ) -> None:
        return None

    def getstate(self) -> tuple[Any, ...]:
        raise NotImplementedError("System entropy source does not have state.")

    def setstate(self, state: tuple[Any, ...]) -> None:
        raise NotImplementedError("System entropy source does not have state.")

    # CPython copies a generator from its state, which this one has none of.
    def __copy__(self) -> "SystemRandom":
        raise NotImplementedError("System entropy source does not have state.")

    def __deepcopy__(self, memo: dict[int, Any]) -> "SystemRandom":
        raise NotImplementedError("System entropy source does not have state.")


_inst = Random()


def seed(a: int | float | str | bytes | bytearray | None = None, version: int = 2) -> None:
    _inst.seed(a, version)


def random() -> float:
    return _inst.random()


def uniform(a: float | int, b: float | int) -> float:
    return _inst.uniform(a, b)


def triangular(
    low: float | int = 0.0, high: float | int = 1.0, mode: float | int | None = None
) -> float:
    return _inst.triangular(low, high, mode)


def randint(a: int, b: int) -> int:
    return _inst.randint(a, b)


def choice[T](seq: Sequence[T]) -> T:
    return _inst.choice(seq)


def randrange(start: int, stop: int | None = None, step: int = 1) -> int:
    return _inst.randrange(start, stop, step)


def sample[T](population: Sequence[T], k: int, *, counts: Iterable[int] | None = None) -> list[T]:
    return _inst.sample(population, k, counts=counts)


def shuffle[T](x: MutableSequence[T]) -> None:
    _inst.shuffle(x)


def choices[T](
    population: Sequence[T],
    weights: Sequence[float] | Sequence[int] | None = None,
    *,
    cum_weights: Sequence[float] | Sequence[int] | None = None,
    k: int = 1,
) -> list[T]:
    return _inst.choices(population, weights, cum_weights=cum_weights, k=k)


def normalvariate(mu: float | int = 0.0, sigma: float | int = 1.0) -> float:
    return _inst.normalvariate(mu, sigma)


def lognormvariate(mu: float | int, sigma: float | int) -> float:
    return _inst.lognormvariate(mu, sigma)


def expovariate(lambd: float | int = 1.0) -> float:
    return _inst.expovariate(lambd)


def vonmisesvariate(mu: float | int, kappa: float | int) -> float:
    return _inst.vonmisesvariate(mu, kappa)


def gammavariate(alpha: float | int, beta: float | int) -> float:
    return _inst.gammavariate(alpha, beta)


def gauss(mu: float | int = 0.0, sigma: float | int = 1.0) -> float:
    return _inst.gauss(mu, sigma)


def betavariate(alpha: float | int, beta: float | int) -> float:
    return _inst.betavariate(alpha, beta)


def binomialvariate(n: int = 1, p: float | int = 0.5) -> int:
    return _inst.binomialvariate(n, p)


def paretovariate(alpha: float | int) -> float:
    return _inst.paretovariate(alpha)


def weibullvariate(alpha: float | int, beta: float | int) -> float:
    return _inst.weibullvariate(alpha, beta)


def getstate() -> tuple[Any, ...]:
    return _inst.getstate()


def setstate(state: tuple[Any, ...]) -> None:
    _inst.setstate(state)


def getrandbits(k: int, /) -> int:
    return _inst.getrandbits(k)


def randbytes(n: int) -> bytes:
    return _inst.randbytes(n)
