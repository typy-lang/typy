"""Fraction, infinite-precision, rational numbers."""

import math
from typing import Any, Self, overload

__all__ = ["Fraction"]

# The modulus and the hash of infinity of CPython's numeric hashes on a 64-bit platform, so a
# fraction hashes as the equal `int` or `float` does.
_HASH_MODULUS = 2305843009213693951
_HASH_INF = 314159


def _power(base: int, exponent: int) -> int:
    """Returns `base ** exponent` for an exponent of zero or more."""
    result = 1
    while exponent > 0:
        if exponent & 1:
            result *= base
        base *= base
        exponent >>= 1
    return result


def _hash_algorithm(numerator: int, denominator: int) -> int:
    try:
        inverse = pow(denominator, -1, _HASH_MODULUS)
    except ValueError:
        # A denominator the modulus divides has no inverse.
        value = _HASH_INF
    else:
        value = hash(hash(abs(numerator)) * inverse)
    result = value if numerator >= 0 else -value
    return -2 if result == -1 else result


def _digits(text: str, start: int, underscores: bool) -> int:
    """Returns the end of the run of decimal digits at `start`, with single underscores
    between digits when `underscores` holds."""
    position = start
    while position < len(text):
        if text[position].isdecimal():
            position += 1
        elif (
            underscores
            and text[position] == "_"
            and position > start
            and position + 1 < len(text)
            and text[position + 1].isdecimal()
        ):
            position += 1
        else:
            break
    return position


def _skip_space(text: str, position: int) -> int:
    while position < len(text) and text[position].isspace():
        position += 1
    return position


def _parse(text: str) -> tuple[int, int]:
    """Returns the numerator and denominator `Fraction` reads from `text`, as its regular
    expression `_RATIONAL_FORMAT` matches it, or raises `ValueError`."""
    invalid = ValueError(f"Invalid literal for Fraction: {text!r}")
    position = _skip_space(text, 0)
    negative = False
    if position < len(text) and text[position] in "+-":
        negative = text[position] == "-"
        position += 1
    starts = position < len(text) and (
        text[position].isdecimal()
        or (
            text[position] == "."
            and position + 1 < len(text)
            and text[position + 1].isdecimal()
        )
    )
    if not starts:
        raise invalid
    end = _digits(text, position, True)
    numerator = int(text[position:end]) if end > position else 0
    denominator = 1
    position = end
    after = _skip_space(text, position)
    if after < len(text) and text[after] == "/":
        start = _skip_space(text, after + 1)
        end = _digits(text, start, True)
        if end == start:
            raise invalid
        denominator = int(text[start:end])
        position = end
    else:
        if position < len(text) and text[position] == ".":
            start = position + 1
            end = _digits(text, start, True)
            decimal = text[start:end].replace("_", "")
            scale = _power(10, len(decimal))
            numerator = numerator * scale + (int(decimal) if decimal else 0)
            denominator *= scale
            position = end
        if position < len(text) and text[position] in "eE":
            start = position + 1
            if start < len(text) and text[start] in "+-":
                start += 1
            end = _digits(text, start, True)
            if end == start or not text[start].isdecimal():
                raise invalid
            exponent = int(text[position + 1 : end])
            if exponent >= 0:
                numerator *= _power(10, exponent)
            else:
                denominator *= _power(10, -exponent)
            position = end
    if _skip_space(text, position) != len(text):
        raise invalid
    if negative:
        numerator = -numerator
    return (numerator, denominator)


def _round_to_exponent(
    n: int, d: int, exponent: int, no_neg_zero: bool = False
) -> tuple[bool, int]:
    """Round a rational number to the nearest multiple of a given power of 10.

    Rounds the rational number n/d to the nearest integer multiple of 10**exponent, rounding
    to the nearest even integer multiple in the case of a tie. Returns a pair (sign: bool,
    significand: int) representing the rounded value (-1)**sign * significand *
    10**exponent.
    """
    if exponent >= 0:
        d *= _power(10, exponent)
    else:
        n *= _power(10, -exponent)
    q, r = divmod(n + (d >> 1), d)
    if r == 0 and d & 1 == 0:
        q &= -2
    sign = q < 0 if no_neg_zero else n < 0
    return (sign, abs(q))


def _round_to_figures(n: int, d: int, figures: int) -> tuple[bool, int, int]:
    """Round a rational number to a given number of significant figures.

    Rounds the rational number n/d to the given number of significant figures using the
    round-ties-to-even rule, and returns a triple (sign: bool, significand: int, exponent:
    int) representing the rounded value (-1)**sign * significand * 10**exponent.
    """
    if n == 0:
        return (False, 0, 1 - figures)
    str_n, str_d = str(abs(n)), str(d)
    m = len(str_n) - len(str_d) + (1 if str_d <= str_n else 0)
    exponent = m - figures
    sign, significand = _round_to_exponent(n, d, exponent)
    if len(str(significand)) == figures + 1:
        significand //= 10
        exponent += 1
    return (sign, significand, exponent)


class _Spec:
    """The fields of a format specification for a fraction, as CPython's two regular
    expressions match them."""

    def __init__(self) -> None:
        self.fill = " "
        self.align = ""
        self.sign = ""
        self.no_neg_zero = False
        self.alternate = False
        self.zeropad = False
        self.width = 0
        self.thousands = ""
        self.precision = -1
        self.fraction_separator = ""
        self.kind = ""


def _parse_spec(spec: str) -> _Spec | None:
    """Returns the fields of `spec`, a general or a float-style specification, or `None`
    when it is neither."""
    found = _Spec()
    position = 0
    if len(spec) >= 2 and spec[1] in "<>=^":
        found.fill = spec[0]
        found.align = spec[1]
        position = 2
    elif len(spec) >= 1 and spec[0] in "<>=^":
        found.align = spec[0]
        position = 1
    if position < len(spec) and spec[position] in "+- ":
        found.sign = spec[position]
        position += 1
    if position < len(spec) and spec[position] == "z":
        found.no_neg_zero = True
        position += 1
    if position < len(spec) and spec[position] == "#":
        found.alternate = True
        position += 1
    if (
        position + 1 < len(spec)
        and spec[position] == "0"
        and spec[position + 1] in "0123456789"
    ):
        found.zeropad = True
        position += 1
    start = position
    while position < len(spec) and spec[position] in "0123456789":
        position += 1
    if position > start:
        found.width = int(spec[start:position])
    if position < len(spec) and spec[position] in ",_":
        found.thousands = spec[position]
        position += 1
    if position < len(spec) and spec[position] == ".":
        if position + 1 >= len(spec) or spec[position + 1] not in ",_0123456789":
            return None
        position += 1
        start = position
        while position < len(spec) and spec[position] in "0123456789":
            position += 1
        if position > start:
            found.precision = int(spec[start:position])
        if position < len(spec) and spec[position] in ",_":
            found.fraction_separator = spec[position]
            position += 1
    if position < len(spec) and spec[position] in "eEfFgG%":
        found.kind = spec[position]
        position += 1
    if position != len(spec):
        return None
    return found


def _aligned(spec: _Spec, sign: str, body: str) -> str:
    padding = spec.fill * (spec.width - len(sign) - len(body))
    align = spec.align or ">"
    if align == ">":
        return padding + sign + body
    if align == "<":
        return sign + body + padding
    if align == "^":
        half = len(padding) // 2
        return padding[:half] + sign + body + padding[half:]
    return sign + padding + body


def _grouped(digits: str, separator: str) -> str:
    """Returns `digits` with `separator` between each group of three from the right."""
    if not separator:
        return digits
    first = 1 + (len(digits) - 1) % 3
    return digits[:first] + "".join(
        separator + digits[position : position + 3]
        for position in range(first, len(digits), 3)
    )


class Fraction:
    """This class implements rational numbers.

    In the two-argument form of the constructor, Fraction(8, 6) will produce a rational
    number equivalent to 4/3. Both arguments must be Rational. The numerator defaults to 0
    and the denominator defaults to 1 so that Fraction(3) == 3 and Fraction() == 0.

    Fractions can also be constructed from:

      - numeric strings similar to those accepted by the float constructor (for example,
        '-2.3' or '1e10')

      - strings of the form '123/456'

      - float and Decimal instances

      - other Rational instances (including integers)
    """

    _numerator: int
    _denominator: int

    @overload
    def __init__(
        self, numerator: "int | Fraction" = 0, denominator: "int | Fraction | None" = None
    ) -> None: ...
    @overload
    def __init__(self, numerator: float | str) -> None: ...
    def __init__(
        self,
        numerator: "int | float | str | Fraction" = 0,
        denominator: "int | Fraction | None" = None,
    ) -> None:
        if denominator is None:
            if isinstance(numerator, int):
                self._numerator = numerator
                self._denominator = 1
            elif isinstance(numerator, float):
                self._numerator, self._denominator = numerator.as_integer_ratio()
            elif isinstance(numerator, str):
                self._numerator, self._denominator = _normalized(*_parse(numerator))
            else:
                self._numerator = numerator._numerator
                self._denominator = numerator._denominator
            return
        if isinstance(numerator, float) or isinstance(numerator, str):
            raise TypeError("both arguments should be Rational instances")
        top = numerator if isinstance(numerator, int) else numerator._numerator
        top_below = 1 if isinstance(numerator, int) else numerator._denominator
        bottom = denominator if isinstance(denominator, int) else denominator._numerator
        bottom_below = 1 if isinstance(denominator, int) else denominator._denominator
        self._numerator, self._denominator = _normalized(
            top * bottom_below, bottom * top_below
        )

    @classmethod
    def from_number(cls, number: "int | float | Fraction") -> "Fraction":
        """Converts a finite real number to a rational number, exactly.

        Beware that Fraction.from_number(0.3) != Fraction(3, 10).
        """
        if isinstance(number, float):
            return Fraction(number)
        return Fraction(number)

    @classmethod
    def from_float(cls, f: int | float) -> "Fraction":
        """Converts a finite float to a rational number, exactly.

        Beware that Fraction.from_float(0.3) != Fraction(3, 10).
        """
        if isinstance(f, float):
            return Fraction(f)
        return Fraction(f)

    def is_integer(self) -> bool:
        """Return True if the Fraction is an integer."""
        return self._denominator == 1

    def as_integer_ratio(self) -> tuple[int, int]:
        """Return a pair of integers, whose ratio is equal to the original Fraction.

        The ratio is in lowest terms and has a positive denominator.
        """
        return (self._numerator, self._denominator)

    def limit_denominator(self, max_denominator: int = 1000000) -> "Fraction":
        """Closest Fraction to self with denominator at most max_denominator."""
        if max_denominator < 1:
            raise ValueError("max_denominator should be at least 1")
        if self._denominator <= max_denominator:
            return Fraction(self)
        p0, q0, p1, q1 = 0, 1, 1, 0
        n, d = self._numerator, self._denominator
        while True:
            a = n // d
            q2 = q0 + a * q1
            if q2 > max_denominator:
                break
            p0, q0, p1, q1 = p1, q1, p0 + a * p1, q2
            n, d = d, n - a * d
        k = (max_denominator - q0) // q1
        if 2 * d * (q0 + k * q1) <= self._denominator:
            return _coprime(p1, q1)
        return _coprime(p0 + k * p1, q0 + k * q1)

    @property
    def numerator(self) -> int:
        return self._numerator

    @property
    def denominator(self) -> int:
        return self._denominator

    @property
    def real(self) -> "Fraction":
        """Real numbers are their real component."""
        return +self

    @property
    def imag(self) -> int:
        """Real numbers have no imaginary component."""
        return 0

    def conjugate(self) -> "Fraction":
        """Conjugate is a no-op for Reals."""
        return +self

    def __repr__(self) -> str:
        """repr(self)"""
        return f"{type(self).__name__}({self._numerator}, {self._denominator})"

    def __str__(self) -> str:
        """str(self)"""
        if self._denominator == 1:
            return str(self._numerator)
        return f"{self._numerator}/{self._denominator}"

    def _format_general(self, spec: _Spec) -> str:
        pos_sign = "" if spec.sign == "-" else spec.sign
        n, d = self._numerator, self._denominator
        if d > 1 or spec.alternate:
            body = f"{_grouped(str(abs(n)), spec.thousands)}/{_grouped(str(d), spec.thousands)}"
        else:
            body = _grouped(str(abs(n)), spec.thousands)
        sign = "-" if n < 0 else pos_sign
        return _aligned(spec, sign, body)

    def _format_float_style(self, spec: _Spec) -> str:
        pos_sign = "" if spec.sign == "-" else spec.sign
        precision = 6 if spec.precision < 0 else spec.precision
        kind = spec.kind
        trim_zeros = kind in "gG" and not spec.alternate
        trim_point = not spec.alternate
        exponent_indicator = "E" if kind in "EFG" else "e"
        zeropad = spec.zeropad or (spec.align == "=" and spec.fill == "0")
        if kind in "fF%":
            exponent = -precision - (2 if kind == "%" else 0)
            negative, significand = _round_to_exponent(
                self._numerator, self._denominator, exponent, spec.no_neg_zero
            )
            scientific = False
            point_pos = precision
        else:
            figures = max(precision, 1) if kind in "gG" else precision + 1
            negative, significand, exponent = _round_to_figures(
                self._numerator, self._denominator, figures
            )
            scientific = kind in "eE" or exponent > 0 or exponent + figures <= -4
            point_pos = figures - 1 if scientific else -exponent
        if kind == "%":
            suffix = "%"
        elif scientific:
            suffix = f"{exponent_indicator}{exponent + point_pos:+03d}"
        else:
            suffix = ""
        digits = str(significand).rjust(point_pos + 1, "0")
        sign = "-" if negative else pos_sign
        leading = digits[: len(digits) - point_pos]
        frac_part = digits[len(digits) - point_pos :]
        if trim_zeros:
            frac_part = frac_part.rstrip("0")
        separator = "" if trim_point and not frac_part else "."
        if spec.fraction_separator:
            frac_part = spec.fraction_separator.join(
                frac_part[position : position + 3] for position in range(0, len(frac_part), 3)
            )
        trailing = separator + frac_part + suffix
        if zeropad:
            min_leading = spec.width - len(sign) - len(trailing)
            leading = leading.zfill(3 * min_leading // 4 + 1 if spec.thousands else min_leading)
        leading = _grouped(leading, spec.thousands)
        return _aligned(spec, sign, leading + trailing)

    def __format__(self, format_spec: str, /) -> str:
        """Format this fraction according to the given format specification."""
        spec = _parse_spec(format_spec)
        if spec is not None:
            general = not spec.kind and not spec.no_neg_zero and not spec.zeropad
            general = general and spec.precision < 0 and not spec.fraction_separator
            if general:
                return self._format_general(spec)
            if spec.kind != "" and (spec.align == "" or not spec.zeropad):
                return self._format_float_style(spec)
        raise ValueError(
            f"Invalid format specifier {format_spec!r} for object of type "
            f"{type(self).__name__!r}"
        )

    @overload
    def __add__(self, other: "int | Fraction") -> "Fraction": ...
    @overload
    def __add__(self, other: float) -> float: ...
    def __add__(self, other: "int | Fraction | float") -> "Fraction | float":
        """a + b"""
        if isinstance(other, float):
            return float(self) + other
        b = _of(other)
        na, da = self._numerator, self._denominator
        nb, db = b._numerator, b._denominator
        g = math.gcd(da, db)
        if g == 1:
            return _coprime(na * db + da * nb, da * db)
        s = da // g
        t = na * (db // g) + nb * s
        g2 = math.gcd(t, g)
        if g2 == 1:
            return _coprime(t, s * db)
        return _coprime(t // g2, s * (db // g2))

    @overload
    def __radd__(self, other: int) -> "Fraction": ...
    @overload
    def __radd__(self, other: float) -> float: ...
    def __radd__(self, other: int | float) -> "Fraction | float":
        """a + b"""
        if isinstance(other, float):
            return other + float(self)
        return Fraction(other) + self

    @overload
    def __sub__(self, other: "int | Fraction") -> "Fraction": ...
    @overload
    def __sub__(self, other: float) -> float: ...
    def __sub__(self, other: "int | Fraction | float") -> "Fraction | float":
        """a - b"""
        if isinstance(other, float):
            return float(self) - other
        b = _of(other)
        na, da = self._numerator, self._denominator
        nb, db = b._numerator, b._denominator
        g = math.gcd(da, db)
        if g == 1:
            return _coprime(na * db - da * nb, da * db)
        s = da // g
        t = na * (db // g) - nb * s
        g2 = math.gcd(t, g)
        if g2 == 1:
            return _coprime(t, s * db)
        return _coprime(t // g2, s * (db // g2))

    @overload
    def __rsub__(self, other: int) -> "Fraction": ...
    @overload
    def __rsub__(self, other: float) -> float: ...
    def __rsub__(self, other: int | float) -> "Fraction | float":
        """a - b"""
        if isinstance(other, float):
            return other - float(self)
        return Fraction(other) - self

    @overload
    def __mul__(self, other: "int | Fraction") -> "Fraction": ...
    @overload
    def __mul__(self, other: float) -> float: ...
    def __mul__(self, other: "int | Fraction | float") -> "Fraction | float":
        """a * b"""
        if isinstance(other, float):
            return float(self) * other
        b = _of(other)
        na, da = self._numerator, self._denominator
        nb, db = b._numerator, b._denominator
        g1 = math.gcd(na, db)
        if g1 > 1:
            na //= g1
            db //= g1
        g2 = math.gcd(nb, da)
        if g2 > 1:
            nb //= g2
            da //= g2
        return _coprime(na * nb, db * da)

    @overload
    def __rmul__(self, other: int) -> "Fraction": ...
    @overload
    def __rmul__(self, other: float) -> float: ...
    def __rmul__(self, other: int | float) -> "Fraction | float":
        """a * b"""
        if isinstance(other, float):
            return other * float(self)
        return Fraction(other) * self

    @overload
    def __truediv__(self, other: "int | Fraction") -> "Fraction": ...
    @overload
    def __truediv__(self, other: float) -> float: ...
    def __truediv__(self, other: "int | Fraction | float") -> "Fraction | float":
        """a / b"""
        if isinstance(other, float):
            return float(self) / other
        b = _of(other)
        nb, db = b._numerator, b._denominator
        if nb == 0:
            raise ZeroDivisionError(f"Fraction({db}, 0)")
        na, da = self._numerator, self._denominator
        g1 = math.gcd(na, nb)
        if g1 > 1:
            na //= g1
            nb //= g1
        g2 = math.gcd(db, da)
        if g2 > 1:
            da //= g2
            db //= g2
        n, d = na * db, nb * da
        if d < 0:
            n, d = -n, -d
        return _coprime(n, d)

    @overload
    def __rtruediv__(self, other: int) -> "Fraction": ...
    @overload
    def __rtruediv__(self, other: float) -> float: ...
    def __rtruediv__(self, other: int | float) -> "Fraction | float":
        """a / b"""
        if isinstance(other, float):
            return other / float(self)
        return Fraction(other) / self

    @overload
    def __floordiv__(self, other: "int | Fraction") -> int: ...
    @overload
    def __floordiv__(self, other: float) -> float: ...
    def __floordiv__(self, other: "int | Fraction | float") -> int | float:
        """a // b"""
        if isinstance(other, float):
            return float(self) // other
        b = _of(other)
        return (self._numerator * b._denominator) // (self._denominator * b._numerator)

    @overload
    def __rfloordiv__(self, other: int) -> int: ...
    @overload
    def __rfloordiv__(self, other: float) -> float: ...
    def __rfloordiv__(self, other: int | float) -> int | float:
        """a // b"""
        if isinstance(other, float):
            return other // float(self)
        return Fraction(other) // self

    @overload
    def __mod__(self, other: "int | Fraction") -> "Fraction": ...
    @overload
    def __mod__(self, other: float) -> float: ...
    def __mod__(self, other: "int | Fraction | float") -> "Fraction | float":
        """a % b"""
        if isinstance(other, float):
            return float(self) % other
        b = _of(other)
        da, db = self._denominator, b._denominator
        return Fraction((self._numerator * db) % (b._numerator * da), da * db)

    @overload
    def __rmod__(self, other: int) -> "Fraction": ...
    @overload
    def __rmod__(self, other: float) -> float: ...
    def __rmod__(self, other: int | float) -> "Fraction | float":
        """a % b"""
        if isinstance(other, float):
            return other % float(self)
        return Fraction(other) % self

    # A `float` operand of `divmod` gives a pair of floats, which TyPy cannot tell from this
    # pair when the program runs, so `divmod` takes an `int` or a fraction.
    def __divmod__(self, other: "int | Fraction") -> "tuple[int, Fraction]":
        """(a // b, a % b)"""
        b = _of(other)
        da, db = self._denominator, b._denominator
        div, n_mod = divmod(self._numerator * db, da * b._numerator)
        return (div, Fraction(n_mod, da * db))

    def __rdivmod__(self, other: int) -> "tuple[int, Fraction]":
        """(a // b, a % b)"""
        return divmod(Fraction(other), self)

    @overload
    def __pow__(self, other: int) -> "Fraction": ...
    @overload
    def __pow__(self, other: "float | Fraction") -> "Fraction | float": ...
    def __pow__(self, other: "int | float | Fraction") -> "Fraction | float":
        """a ** b

        If b is not an integer, the result will be a float or complex since roots are
        generally irrational. If b is an integer, the result will be rational.
        """
        # A float power is `math.pow`'s, as CPython's `**` gives it but for a negative base
        # and a fractional exponent, whose `complex` result TyPy has no type for.
        if isinstance(other, float):
            return math.pow(float(self), other)
        if isinstance(other, Fraction):
            if other._denominator != 1:
                return math.pow(float(self), float(other))
            power = other._numerator
        else:
            power = other
        if power >= 0:
            return _coprime(_power(self._numerator, power), _power(self._denominator, power))
        if self._numerator > 0:
            return _coprime(_power(self._denominator, -power), _power(self._numerator, -power))
        if self._numerator == 0:
            raise ZeroDivisionError(f"Fraction({_power(self._denominator, -power)}, 0)")
        return _coprime(
            _power(-self._denominator, -power), _power(-self._numerator, -power)
        )

    @overload
    def __rpow__(self, other: int) -> "int | Fraction | float": ...
    @overload
    def __rpow__(self, other: float) -> float: ...
    def __rpow__(self, other: int | float) -> "int | Fraction | float":
        """a ** b"""
        if isinstance(other, float):
            if self._denominator == 1:
                return other**self._numerator
            return math.pow(other, float(self))
        if self._denominator == 1 and self._numerator >= 0:
            return _power(other, self._numerator)
        if self._denominator == 1:
            return Fraction(other) ** self._numerator
        return math.pow(float(other), float(self))

    def __pos__(self) -> "Fraction":
        """+a: Coerces a subclass instance to Fraction"""
        return _coprime(self._numerator, self._denominator)

    def __neg__(self) -> "Fraction":
        """-a"""
        return _coprime(-self._numerator, self._denominator)

    def __abs__(self) -> "Fraction":
        """abs(a)"""
        return _coprime(abs(self._numerator), self._denominator)

    def __int__(self) -> int:
        """int(a)"""
        if self._numerator < 0:
            return -(-self._numerator // self._denominator)
        return self._numerator // self._denominator

    def __trunc__(self) -> int:
        """math.trunc(a)"""
        if self._numerator < 0:
            return -(-self._numerator // self._denominator)
        return self._numerator // self._denominator

    def __floor__(self) -> int:
        """math.floor(a)"""
        return self._numerator // self._denominator

    def __ceil__(self) -> int:
        """math.ceil(a)"""
        return -(-self._numerator // self._denominator)

    def __float__(self) -> float:
        """float(self) = self.numerator / self.denominator"""
        return self._numerator / self._denominator

    @overload
    def __round__(self, ndigits: None = None) -> int: ...
    @overload
    def __round__(self, ndigits: int) -> "Fraction": ...
    def __round__(self, ndigits: int | None = None) -> "int | Fraction":
        """round(self, ndigits)

        Rounds half toward even.
        """
        if ndigits is None:
            d = self._denominator
            floor, remainder = divmod(self._numerator, d)
            if remainder * 2 < d:
                return floor
            if remainder * 2 > d:
                return floor + 1
            if floor % 2 == 0:
                return floor
            return floor + 1
        shift = _power(10, abs(ndigits))
        if ndigits > 0:
            return Fraction(round(self * shift), shift)
        return Fraction(round(self / shift) * shift)

    def __hash__(self) -> int:
        """hash(self)"""
        return _hash_algorithm(self._numerator, self._denominator)

    def __eq__(self, other: object) -> bool:
        """a == b"""
        if isinstance(other, int):
            return self._numerator == other and self._denominator == 1
        if isinstance(other, Fraction):
            return (
                self._numerator == other._numerator and self._denominator == other._denominator
            )
        if isinstance(other, float):
            if math.isnan(other) or math.isinf(other):
                return 0.0 == other
            return self == Fraction(other)
        return False

    def __ne__(self, other: object) -> bool:
        """a != b"""
        return not self == other

    def _compare(self, other: "int | Fraction | float") -> int:
        """Returns the sign of `self - other`; a NaN compares as neither."""
        if isinstance(other, float):
            if math.isinf(other):
                return -1 if other > 0 else 1
            b = Fraction(other)
        else:
            b = _of(other)
        left = self._numerator * b._denominator
        right = self._denominator * b._numerator
        return (left > right) - (left < right)

    def __lt__(self, other: "int | Fraction | float") -> bool:
        """a < b"""
        if isinstance(other, float) and math.isnan(other):
            return False
        return self._compare(other) < 0

    def __gt__(self, other: "int | Fraction | float") -> bool:
        """a > b"""
        if isinstance(other, float) and math.isnan(other):
            return False
        return self._compare(other) > 0

    def __le__(self, other: "int | Fraction | float") -> bool:
        """a <= b"""
        if isinstance(other, float) and math.isnan(other):
            return False
        return self._compare(other) <= 0

    def __ge__(self, other: "int | Fraction | float") -> bool:
        """a >= b"""
        if isinstance(other, float) and math.isnan(other):
            return False
        return self._compare(other) >= 0

    def __bool__(self) -> bool:
        """a != 0"""
        return self._numerator != 0

    # support for copy and deepcopy

    # A Fraction is immutable, so it is its own copy. CPython calls a subclass to copy its
    # instance, which waits for calls of a class known only when the program runs (CLS-39,
    # planned for 0.14); until then an instance of a subclass is its own copy too.
    def __copy__(self) -> Self:
        return self

    def __deepcopy__(self, memo: dict[int, Any]) -> Self:
        return self


def _normalized(numerator: int, denominator: int) -> tuple[int, int]:
    """Returns `numerator / denominator` in lowest terms with a positive denominator."""
    if denominator == 0:
        raise ZeroDivisionError(f"Fraction({numerator}, 0)")
    g = math.gcd(numerator, denominator)
    if denominator < 0:
        g = -g
    return (numerator // g, denominator // g)


def _coprime(numerator: int, denominator: int) -> Fraction:
    """Returns the fraction of a numerator and a positive denominator in lowest terms."""
    return Fraction(numerator, denominator)


def _of(value: "int | Fraction") -> Fraction:
    return value if isinstance(value, Fraction) else Fraction(value)
