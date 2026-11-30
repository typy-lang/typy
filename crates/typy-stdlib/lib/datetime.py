"""Specific date/time and related types.

See https://data.iana.org/time-zones/tz-link.html for
time zone and DST data sources.
"""

import math as _math
import time as _time
from typing import Any, ClassVar, NamedTuple, overload

__all__ = (
    "date",
    "datetime",
    "time",
    "timedelta",
    "timezone",
    "tzinfo",
    "MINYEAR",
    "MAXYEAR",
    "UTC",
)


def _cmp(x: Any, y: Any) -> int:
    return 0 if x == y else 1 if x > y else -1


MINYEAR = 1
MAXYEAR = 9999
_MAXORDINAL = 3652059  # date.max.toordinal()

# Utility functions, adapted from Python's Demo/classes/Dates.py, which also assumes the
# current Gregorian calendar indefinitely extended in both directions.

_DAYS_IN_MONTH = [-1, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
_DAYS_BEFORE_MONTH = [-1, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]


def _is_leap(year: int) -> bool:
    "year -> 1 if leap year, else 0."
    return year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)


def _days_before_year(year: int) -> int:
    "year -> number of days before January 1st of year."
    y = year - 1
    return y * 365 + y // 4 - y // 100 + y // 400


def _days_in_month(year: int, month: int) -> int:
    "year, month -> number of days in that month in that year."
    if month == 2 and _is_leap(year):
        return 29
    return _DAYS_IN_MONTH[month]


def _days_before_month(year: int, month: int) -> int:
    "year, month -> number of days in year preceding first day of month."
    return _DAYS_BEFORE_MONTH[month] + (1 if month > 2 and _is_leap(year) else 0)


def _ymd2ord(year: int, month: int, day: int) -> int:
    "year, month, day -> ordinal, considering 01-Jan-0001 as day 1."
    return _days_before_year(year) + _days_before_month(year, month) + day


_DI400Y = _days_before_year(401)  # number of days in 400 years
_DI100Y = _days_before_year(101)  # number of days in 100 years
_DI4Y = _days_before_year(5)  # number of days in 4 years


def _ord2ymd(n: int) -> tuple[int, int, int]:
    "ordinal -> (year, month, day), considering 01-Jan-0001 as day 1."
    n -= 1
    n400, n = divmod(n, _DI400Y)
    year = n400 * 400 + 1
    n100, n = divmod(n, _DI100Y)
    n4, n = divmod(n, _DI4Y)
    n1, n = divmod(n, 365)
    year += n100 * 100 + n4 * 4 + n1
    if n1 == 4 or n100 == 4:
        return (year - 1, 12, 31)
    leapyear = n1 == 3 and (n4 != 24 or n100 == 3)
    month = (n + 50) >> 5
    preceding = _DAYS_BEFORE_MONTH[month] + (1 if month > 2 and leapyear else 0)
    if preceding > n:
        month -= 1
        preceding -= _DAYS_IN_MONTH[month] + (1 if month == 2 and leapyear else 0)
    n -= preceding
    return (year, month, n + 1)


_MONTHNAMES = [
    "", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
]
_DAYNAMES = ["", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]


def _plus(left: int | float, right: int | float) -> int | float:
    """Returns `left + right` as Python adds an `int` and a `float`."""
    if isinstance(left, int) and isinstance(right, int):
        return left + right
    return float(left) + float(right)


def _times(value: int | float, factor: int) -> int | float:
    """Returns `value * factor` as Python multiplies an `int` or a `float` by an `int`."""
    if isinstance(value, int):
        return value * factor
    return value * factor


def _divide_and_round(a: int, b: int) -> int:
    """divide a by b and round result to the nearest integer

    When the ratio is exactly half-way between two integers,
    the even integer is returned.
    """
    q, r = divmod(a, b)
    r *= 2
    greater_than_half = r > b if b > 0 else r < b
    if greater_than_half or r == b and q % 2 == 1:
        q += 1
    return q


class timedelta:
    """Represent the difference between two datetime objects.

    Supported operators:

    - add, subtract timedelta
    - unary plus, minus, abs
    - compare to timedelta
    - multiply, divide by int

    In addition, datetime supports subtraction of two datetime objects
    returning a timedelta, and addition or subtraction of a datetime
    and a timedelta giving a datetime.

    Representation: (days, seconds, microseconds).
    """

    min: "ClassVar[timedelta]"
    max: "ClassVar[timedelta]"
    resolution: "ClassVar[timedelta]"

    _days: int
    _seconds: int
    _microseconds: int

    def __init__(
        self,
        days: int | float = 0,
        seconds: int | float = 0,
        microseconds: int | float = 0,
        milliseconds: int | float = 0,
        minutes: int | float = 0,
        hours: int | float = 0,
        weeks: int | float = 0,
    ) -> None:
        d = s = 0
        whole_days = _plus(days, _times(weeks, 7))
        whole_seconds = _plus(seconds, _plus(_times(minutes, 60), _times(hours, 3600)))
        micro = _plus(microseconds, _times(milliseconds, 1000))
        daysecondsfrac = 0.0
        if isinstance(whole_days, float):
            dayfrac, day_whole = _math.modf(whole_days)
            daysecondsfrac, daysecondswhole = _math.modf(dayfrac * (24.0 * 3600.0))
            s = int(daysecondswhole)
            d = int(day_whole)
        else:
            d = whole_days
        if isinstance(whole_seconds, float):
            secondsfrac, seconds_whole = _math.modf(whole_seconds)
            int_seconds = int(seconds_whole)
            secondsfrac += daysecondsfrac
        else:
            secondsfrac = daysecondsfrac
            int_seconds = whole_seconds
        more_days, int_seconds = divmod(int_seconds, 24 * 3600)
        d += more_days
        s += int_seconds
        usdouble = secondsfrac * 1e6
        if isinstance(micro, float):
            us = round(micro + usdouble)
            more_seconds, us = divmod(us, 1000000)
            more_days, more_seconds = divmod(more_seconds, 24 * 3600)
            d += more_days
            s += more_seconds
        else:
            more_seconds, us = divmod(micro, 1000000)
            more_days, more_seconds = divmod(more_seconds, 24 * 3600)
            d += more_days
            s += more_seconds
            us = round(us + usdouble)
        more_seconds, us = divmod(us, 1000000)
        s += more_seconds
        more_days, s = divmod(s, 24 * 3600)
        d += more_days
        if abs(d) > 999999999:
            raise OverflowError(f"days={d}; must have magnitude <= 999999999")
        self._days = d
        self._seconds = s
        self._microseconds = us

    def __repr__(self) -> str:
        args: list[str] = []
        if self._days:
            args.append(f"days={self._days}")
        if self._seconds:
            args.append(f"seconds={self._seconds}")
        if self._microseconds:
            args.append(f"microseconds={self._microseconds}")
        if not args:
            args.append("0")
        # CPython's own class names its module; a class derived from it shows its name alone.
        module = "datetime." if type(self) is timedelta else ""
        return f"{module}{type(self).__name__}({', '.join(args)})"

    def __str__(self) -> str:
        mm, ss = divmod(self._seconds, 60)
        hh, mm = divmod(mm, 60)
        text = f"{hh}:{mm:02d}:{ss:02d}"
        if self._days:
            plural = "s" if abs(self._days) != 1 else ""
            text = f"{self._days} day{plural}, " + text
        if self._microseconds:
            text = text + f".{self._microseconds:06d}"
        return text

    def total_seconds(self) -> float:
        """Total seconds in the duration."""
        return (
            (self._days * 86400 + self._seconds) * 1000000 + self._microseconds
        ) / 1000000

    @property
    def days(self) -> int:
        """days"""
        return self._days

    @property
    def seconds(self) -> int:
        """seconds"""
        return self._seconds

    @property
    def microseconds(self) -> int:
        """microseconds"""
        return self._microseconds

    def __add__(self, other: "timedelta") -> "timedelta":
        return timedelta(
            self._days + other._days,
            self._seconds + other._seconds,
            self._microseconds + other._microseconds,
        )

    def __radd__(self, other: "timedelta") -> "timedelta":
        return self + other

    def __sub__(self, other: "timedelta") -> "timedelta":
        return timedelta(
            self._days - other._days,
            self._seconds - other._seconds,
            self._microseconds - other._microseconds,
        )

    def __rsub__(self, other: "timedelta") -> "timedelta":
        return -self + other

    def __neg__(self) -> "timedelta":
        return timedelta(-self._days, -self._seconds, -self._microseconds)

    def __pos__(self) -> "timedelta":
        return self

    def __abs__(self) -> "timedelta":
        if self._days < 0:
            return -self
        return self

    def __mul__(self, other: int | float) -> "timedelta":
        if isinstance(other, int):
            return timedelta(
                self._days * other, self._seconds * other, self._microseconds * other
            )
        usec = self._to_microseconds()
        a, b = other.as_integer_ratio()
        return timedelta(0, 0, _divide_and_round(usec * a, b))

    def __rmul__(self, other: int | float) -> "timedelta":
        return self * other

    def _to_microseconds(self) -> int:
        return (self._days * (24 * 3600) + self._seconds) * 1000000 + self._microseconds

    @overload
    def __floordiv__(self, other: "timedelta") -> int: ...
    @overload
    def __floordiv__(self, other: int) -> "timedelta": ...
    def __floordiv__(self, other: "timedelta | int") -> "int | timedelta":
        usec = self._to_microseconds()
        if isinstance(other, timedelta):
            return usec // other._to_microseconds()
        return timedelta(0, 0, usec // other)

    @overload
    def __truediv__(self, other: "timedelta") -> float: ...
    @overload
    def __truediv__(self, other: int | float) -> "timedelta": ...
    def __truediv__(self, other: "timedelta | int | float") -> "float | timedelta":
        usec = self._to_microseconds()
        if isinstance(other, timedelta):
            return usec / other._to_microseconds()
        if isinstance(other, int):
            return timedelta(0, 0, _divide_and_round(usec, other))
        a, b = other.as_integer_ratio()
        return timedelta(0, 0, _divide_and_round(b * usec, a))

    def __mod__(self, other: "timedelta") -> "timedelta":
        r = self._to_microseconds() % other._to_microseconds()
        return timedelta(0, 0, r)

    def __divmod__(self, other: "timedelta") -> "tuple[int, timedelta]":
        q, r = divmod(self._to_microseconds(), other._to_microseconds())
        return (q, timedelta(0, 0, r))

    def __eq__(self, other: object) -> bool:
        if isinstance(other, timedelta):
            return self._cmp(other) == 0
        return False

    def __ne__(self, other: object) -> bool:
        return not self == other

    def __le__(self, other: "timedelta") -> bool:
        return self._cmp(other) <= 0

    def __lt__(self, other: "timedelta") -> bool:
        return self._cmp(other) < 0

    def __ge__(self, other: "timedelta") -> bool:
        return self._cmp(other) >= 0

    def __gt__(self, other: "timedelta") -> bool:
        return self._cmp(other) > 0

    def _cmp(self, other: "timedelta") -> int:
        return _cmp(self._getstate(), other._getstate())

    def __hash__(self) -> int:
        return hash(self._getstate())

    def __bool__(self) -> bool:
        return self._days != 0 or self._seconds != 0 or self._microseconds != 0

    def _getstate(self) -> tuple[int, int, int]:
        return (self._days, self._seconds, self._microseconds)


timedelta.min = timedelta(-999999999)
timedelta.max = timedelta(days=999999999, hours=23, minutes=59, seconds=59, microseconds=999999)
timedelta.resolution = timedelta(microseconds=1)


def _type_name(value: object) -> str:
    """Returns the name CPython's messages give the class of `value`: `datetime.date` for a
    class of this module, and the name alone for a class derived from one."""
    name = type(value).__name__
    if (
        type(value) is date
        or type(value) is datetime
        or type(value) is time
        or type(value) is timedelta
        or type(value) is timezone
    ):
        return "datetime." + name
    return name


def _unsupported(operator: str, left: object, right: object) -> TypeError:
    """Returns the error CPython raises for an operator neither operand supports."""
    return TypeError(
        f"unsupported operand type(s) for {operator}: '{_type_name(left)}' and "
        f"'{_type_name(right)}'"
    )


def _build_struct_time(
    y: int, m: int, d: int, hh: int, mm: int, ss: int, dstflag: int
) -> _time.struct_time:
    wday = (_ymd2ord(y, m, d) + 6) % 7
    dnum = _days_before_month(y, m) + d
    return _time.struct_time((y, m, d, hh, mm, ss, wday, dnum, dstflag))


def _format_time(hh: int, mm: int, ss: int, us: int, timespec: str = "auto") -> str:
    if timespec == "auto":
        timespec = "microseconds" if us else "seconds"
    if timespec == "hours":
        return f"{hh:02d}"
    if timespec == "minutes":
        return f"{hh:02d}:{mm:02d}"
    if timespec == "seconds":
        return f"{hh:02d}:{mm:02d}:{ss:02d}"
    if timespec == "milliseconds":
        return f"{hh:02d}:{mm:02d}:{ss:02d}.{us // 1000:03d}"
    if timespec == "microseconds":
        return f"{hh:02d}:{mm:02d}:{ss:02d}.{us:06d}"
    raise ValueError("Unknown timespec value")


def _format_offset(off: timedelta | None, sep: str = ":") -> str:
    text = ""
    if off is not None:
        if off.days < 0:
            sign = "-"
            off = -off
        else:
            sign = "+"
        hh, rest = divmod(off, timedelta(hours=1))
        mm, ss = divmod(rest, timedelta(minutes=1))
        text += f"{sign}{hh:02d}{sep}{mm:02d}"
        if bool(ss) or ss.microseconds != 0:
            text += f"{sep}{ss.seconds:02d}"
            if ss.microseconds:
                text += f".{ss.microseconds:06d}"
    return text


def _wrap_strftime(
    format: str,
    timetuple: _time.struct_time,
    microsecond: int,
    zone: "tuple[timedelta | None, str | None] | None",
) -> str:
    """Returns `format` formatted for a time tuple, with `%f`, `%z`, `%:z` and `%Z` written
    first from the object's microseconds and, for a time or a datetime, its `zone`, its
    offset and name; a date has none."""
    parts: list[str] = []
    i, n = 0, len(format)
    while i < n:
        ch = format[i]
        i += 1
        if ch != "%":
            parts.append(ch)
            continue
        if i >= n:
            parts.append("%")
            continue
        ch = format[i]
        i += 1
        if ch == "f":
            parts.append(f"{microsecond:06d}")
        elif ch == "z":
            parts.append("" if zone is None else _format_offset(zone[0], sep=""))
        elif ch == ":":
            if i < n:
                ch2 = format[i]
                i += 1
                if ch2 == "z":
                    parts.append("" if zone is None else _format_offset(zone[0], sep=":"))
                else:
                    parts.append("%" + ch + ch2)
            else:
                parts.append("%" + ch)
        elif ch == "Z":
            name = None if zone is None else zone[1]
            parts.append("" if name is None else name.replace("%", "%%"))
        elif ch in "YGFC" and timetuple.tm_year < 1000:
            # The C library writes a year below 1000 without its zeros, which CPython adds.
            if ch == "G":
                year = int(_time.strftime("%G", timetuple))
            else:
                year = timetuple.tm_year
            if ch == "C":
                parts.append(f"{year // 100:02}")
            else:
                parts.append(f"{year:04}")
                if ch == "F":
                    parts.append(f"-{timetuple.tm_mon:02}-{timetuple.tm_mday:02}")
        else:
            parts.append("%" + ch)
    return _time.strftime("".join(parts), timetuple)


def _read_isoformat_component(s: str, n: int) -> int:
    if len(s) != n or not s.isdigit():
        raise ValueError("Invalid isoformat string")
    return int(s)


def _parse_isoformat_date(dtstr: str) -> tuple[int, int, int]:
    if len(dtstr) not in (7, 8, 10):
        raise ValueError("Invalid isoformat string")
    if not dtstr.isascii():
        raise ValueError("Invalid isoformat string")
    year = _read_isoformat_component(dtstr[0:4], 4)
    has_sep = dtstr[4] == "-"
    pos = 4 + (1 if has_sep else 0)
    if dtstr[pos : pos + 1] == "W":
        pos += 1
        weekno = _read_isoformat_component(dtstr[pos : pos + 2], 2)
        pos += 2
        dayno = 1
        if len(dtstr) > pos:
            if (dtstr[pos : pos + 1] == "-") != has_sep:
                raise ValueError("Inconsistent use of dash separator")
            pos += 1 if has_sep else 0
            dayno = _read_isoformat_component(dtstr[pos : pos + 1], 1)
        return _isoweek_to_gregorian(year, weekno, dayno)
    month = _read_isoformat_component(dtstr[pos : pos + 2], 2)
    pos += 2
    if (dtstr[pos : pos + 1] == "-") != has_sep:
        raise ValueError("Inconsistent use of dash separator")
    pos += 1 if has_sep else 0
    day = _read_isoformat_component(dtstr[pos : pos + 2], 2)
    return (year, month, day)


def _isoweek1monday(year: int) -> int:
    # Helper to calculate the day number of the Monday starting week 1
    THURSDAY = 3
    firstday = _ymd2ord(year, 1, 1)
    firstweekday = (firstday + 6) % 7  # See weekday() above
    week1monday = firstday - firstweekday
    if firstweekday > THURSDAY:
        week1monday += 7
    return week1monday


def _isoweek_to_gregorian(year: int, week: int, day: int) -> tuple[int, int, int]:
    if not MINYEAR <= year <= MAXYEAR:
        raise ValueError(f"year must be in {MINYEAR}..{MAXYEAR}, not {year}")
    if not 0 < week < 53:
        out_of_range = True
        if week == 53:
            first_weekday = _ymd2ord(year, 1, 1) % 7
            if first_weekday == 4 or (first_weekday == 3 and _is_leap(year)):
                out_of_range = False
        if out_of_range:
            raise ValueError(f"Invalid week: {week}")
    if not 0 < day < 8:
        raise ValueError(f"Invalid weekday: {day} (range is [1, 7])")
    day_offset = (week - 1) * 7 + (day - 1)
    day_1 = _isoweek1monday(year)
    return _ord2ymd(day_1 + day_offset)


def _check_date_fields(year: int, month: int, day: int) -> None:
    if not MINYEAR <= year <= MAXYEAR:
        raise ValueError(f"year must be in {MINYEAR}..{MAXYEAR}, not {year}")
    if not 1 <= month <= 12:
        raise ValueError(f"month must be in 1..12, not {month}")
    dim = _days_in_month(year, month)
    if not 1 <= day <= dim:
        raise ValueError(f"day {day} must be in range 1..{dim} for month {month} in year {year}")


class _IsoCalendarDate(NamedTuple):
    year: int
    week: int
    weekday: int

    def __repr__(self) -> str:
        return (
            f"datetime.IsoCalendarDate(year={self.year}, week={self.week}, "
            f"weekday={self.weekday})"
        )


class date:
    """Concrete date type.

    Constructors:

    __new__()
    fromtimestamp()
    today()
    fromordinal()

    Operators:

    __repr__, __str__
    __eq__, __le__, __lt__, __ge__, __gt__, __hash__
    __add__, __radd__, __sub__ (add/radd only with timedelta arg)

    Methods:

    timetuple()
    toordinal()
    weekday()
    isoweekday(), isocalendar(), isoformat()
    ctime()
    strftime()

    Properties (readonly):
    year, month, day
    """

    min: "ClassVar[date]"
    max: "ClassVar[date]"
    resolution: "ClassVar[timedelta]"

    _year: int
    _month: int
    _day: int

    def __init__(self, year: int, month: int, day: int) -> None:
        _check_date_fields(year, month, day)
        self._year = year
        self._month = month
        self._day = day

    @classmethod
    def _made(cls, year: int, month: int, day: int) -> "date":
        return cls(year, month, day)

    @classmethod
    def fromtimestamp(cls, timestamp: int | float, /) -> "date":
        "Construct a date from a POSIX timestamp (like time.time())."
        local = _time.localtime(timestamp)
        return cls(local.tm_year, local.tm_mon, local.tm_mday)

    @classmethod
    def today(cls) -> "date":
        "Construct a date from time.time()."
        return cls.fromtimestamp(_time.time())

    @classmethod
    def fromordinal(cls, n: int, /) -> "date":
        """Construct a date from a proleptic Gregorian ordinal.

        January 1 of year 1 is day 1.  Only the year, month and day are
        non-zero in the result.
        """
        if n < 1:
            raise ValueError("ordinal must be >= 1")
        y, m, d = _ord2ymd(n)
        return cls(y, m, d)

    @classmethod
    def fromisoformat(cls, date_string: str, /) -> "date":
        """Construct a date from a string in ISO 8601 format."""
        if not date_string.isascii() or len(date_string) not in (7, 8, 10):
            raise ValueError(f"Invalid isoformat string: {date_string!r}")
        try:
            y, m, d = _parse_isoformat_date(date_string)
        except ValueError:
            raise ValueError(f"Invalid isoformat string: {date_string!r}")
        return cls(y, m, d)

    @classmethod
    def fromisocalendar(cls, year: int, week: int, day: int) -> "date":
        """Construct a date from the ISO year, week number and weekday.

        This is the inverse of the date.isocalendar() function"""
        y, m, d = _isoweek_to_gregorian(year, week, day)
        return cls(y, m, d)

    @classmethod
    def strptime(cls, date_string: str, format: str, /) -> "date":
        """Parse string according to the given date format (like time.strptime())."""
        # Python 3.14's, which a program reads from that floor (LIB-32). `_strptime`
        # computes dates with this module, so it is imported here.
        import _strptime

        parsed = _strptime.strptime(date_string, format)
        return cls(parsed.year, parsed.month, parsed.day)

    def __repr__(self) -> str:
        """Convert to formal string, for repr().

        >>> d = date(2010, 1, 1)
        >>> repr(d)
        'datetime.date(2010, 1, 1)'
        """
        return f"{_type_name(self)}({self._year}, {self._month}, {self._day})"

    def ctime(self) -> str:
        "Return ctime() style string."
        weekday = self.toordinal() % 7 or 7
        return (
            f"{_DAYNAMES[weekday]} {_MONTHNAMES[self._month]} {self._day:2d} 00:00:00 "
            f"{self._year:04d}"
        )

    def strftime(self, format: str) -> str:
        """
        Format using strftime().

        Example: "%d/%m/%Y, %H:%M:%S"
        """
        return _wrap_strftime(format, self.timetuple(), 0, None)

    def __format__(self, fmt: str, /) -> str:
        if len(fmt) != 0:
            return self.strftime(fmt)
        return str(self)

    def isoformat(self) -> str:
        """Return the date formatted according to ISO.

        This is 'YYYY-MM-DD'.
        """
        return f"{self._year:04d}-{self._month:02d}-{self._day:02d}"

    def __str__(self) -> str:
        return self.isoformat()

    @property
    def year(self) -> int:
        """year (1-9999)"""
        return self._year

    @property
    def month(self) -> int:
        """month (1-12)"""
        return self._month

    @property
    def day(self) -> int:
        """day (1-31)"""
        return self._day

    def timetuple(self) -> _time.struct_time:
        "Return local time tuple compatible with time.localtime()."
        return _build_struct_time(self._year, self._month, self._day, 0, 0, 0, -1)

    def toordinal(self) -> int:
        """Return proleptic Gregorian ordinal for the year, month and day.

        January 1 of year 1 is day 1.  Only the year, month and day values
        contribute to the result.
        """
        return _ymd2ord(self._year, self._month, self._day)

    def replace(
        self, year: int | None = None, month: int | None = None, day: int | None = None
    ) -> "date":
        """Return a new date with new values for the specified fields."""
        return self._made(
            self._year if year is None else year,
            self._month if month is None else month,
            self._day if day is None else day,
        )

    def __eq__(self, other: object) -> bool:
        if isinstance(other, date) and not isinstance(other, datetime):
            return self._cmp(other) == 0
        return False

    def __ne__(self, other: object) -> bool:
        return not self == other

    def _order(self, other: "date", operator: str) -> int:
        if isinstance(other, datetime) and not isinstance(self, datetime):
            raise TypeError(
                f"'{operator}' not supported between instances of '{_type_name(self)}' and "
                f"'{_type_name(other)}'"
            )
        return self._cmp(other)

    def __le__(self, other: "date") -> bool:
        return self._order(other, "<=") <= 0

    def __lt__(self, other: "date") -> bool:
        return self._order(other, "<") < 0

    def __ge__(self, other: "date") -> bool:
        return self._order(other, ">=") >= 0

    def __gt__(self, other: "date") -> bool:
        return self._order(other, ">") > 0

    def _cmp(self, other: "date") -> int:
        return _cmp(
            (self._year, self._month, self._day), (other._year, other._month, other._day)
        )

    def __hash__(self) -> int:
        "Hash."
        return hash((self._year, self._month, self._day))

    def __add__(self, other: timedelta) -> "date":
        "Add a date to a timedelta."
        o = self.toordinal() + other.days
        if 0 < o <= _MAXORDINAL:
            y, m, d = _ord2ymd(o)
            return self._made(y, m, d)
        raise OverflowError("date value out of range")

    def __radd__(self, other: timedelta) -> "date":
        return self + other

    @overload
    def __sub__(self, other: timedelta) -> "date": ...
    @overload
    def __sub__(self, other: "date") -> timedelta: ...
    def __sub__(self, other: "timedelta | date") -> "date | timedelta":
        """Subtract two dates, or a date and a timedelta."""
        if isinstance(other, timedelta):
            return self + timedelta(-other.days)
        if isinstance(other, datetime):
            raise _unsupported("-", self, other)
        return timedelta(self.toordinal() - other.toordinal())

    def weekday(self) -> int:
        "Return day of the week, where Monday == 0 ... Sunday == 6."
        return (self.toordinal() + 6) % 7

    def isoweekday(self) -> int:
        "Return day of the week, where Monday == 1 ... Sunday == 7."
        # 1-Jan-0001 is a Monday
        return self.toordinal() % 7 or 7

    def isocalendar(self) -> "_IsoCalendarDate":
        """Return a named tuple containing ISO year, week number, and weekday.

        The first ISO week of the year is the (Mon-Sun) week
        containing the year's first Thursday; everything else derives
        from that.

        The first week is 1; Monday is 1 ... Sunday is 7.

        ISO calendar algorithm taken from
        https://www.phys.uu.nl/~vgent/calendar/isocalendar.htm
        (used with permission)
        """
        year = self._year
        week1monday = _isoweek1monday(year)
        today = _ymd2ord(self._year, self._month, self._day)
        # Internally, week and day have origin 0
        week, day = divmod(today - week1monday, 7)
        if week < 0:
            year -= 1
            week1monday = _isoweek1monday(year)
            week, day = divmod(today - week1monday, 7)
        elif week >= 52:
            if today >= _isoweek1monday(year + 1):
                year += 1
                week = 0
        return _IsoCalendarDate(year, week + 1, day + 1)



class tzinfo:
    """Abstract base class for time zone info classes.

    Subclasses must override the tzname(), utcoffset() and dst() methods.
    """

    def tzname(self, dt: "datetime | None", /) -> str | None:
        "datetime -> string name of time zone."
        raise NotImplementedError("tzinfo subclass must override tzname()")

    def utcoffset(self, dt: "datetime | None", /) -> timedelta | None:
        """datetime -> timedelta, positive for east of UTC, negative for west of UTC"""
        raise NotImplementedError("tzinfo subclass must override utcoffset()")

    def dst(self, dt: "datetime | None", /) -> timedelta | None:
        """datetime -> DST offset as timedelta, positive for east of UTC.

        Return 0 if DST not in effect.  utcoffset() must include the DST
        offset.
        """
        raise NotImplementedError("tzinfo subclass must override dst()")

    def fromutc(self, dt: "datetime", /) -> "datetime":
        "datetime in UTC -> datetime in local time."
        if dt.tzinfo is not self:
            raise ValueError("fromutc: dt.tzinfo is not self")
        dtoff = dt.utcoffset()
        if dtoff is None:
            raise ValueError("fromutc() requires a non-None utcoffset() result")
        dtdst = dt.dst()
        if dtdst is None:
            raise ValueError("fromutc() requires a non-None dst() result")
        delta = dtoff - dtdst
        if delta:
            dt += delta
            dtdst = dt.dst()
            if dtdst is None:
                raise ValueError("fromutc(): dt.dst gave inconsistent results; cannot convert")
        return dt + dtdst


def _check_time_fields(hour: int, minute: int, second: int, microsecond: int, fold: int) -> None:
    if not 0 <= hour <= 23:
        raise ValueError(f"hour must be in 0..23, not {hour}")
    if not 0 <= minute <= 59:
        raise ValueError(f"minute must be in 0..59, not {minute}")
    if not 0 <= second <= 59:
        raise ValueError(f"second must be in 0..59, not {second}")
    if not 0 <= microsecond <= 999999:
        raise ValueError(f"microsecond must be in 0..999999, not {microsecond}")
    if fold not in (0, 1):
        raise ValueError(f"fold must be either 0 or 1, not {fold}")


def _check_utc_offset(offset: timedelta | None) -> None:
    if offset is None:
        return
    if not -timedelta(1) < offset < timedelta(1):
        raise ValueError(
            "offset must be a timedelta strictly between -timedelta(hours=24) and "
            f"timedelta(hours=24), not {offset!r}"
        )


_FRACTION_CORRECTION = [100000, 10000, 1000, 100, 10]


def _parse_hh_mm_ss_ff(tstr: str) -> list[int]:
    # Parses things of the form HH[:?MM[:?SS[{.,}fff[fff]]]]
    len_str = len(tstr)
    time_comps = [0, 0, 0, 0]
    pos = 0
    has_sep = False
    for comp in range(0, 3):
        time_comps[comp] = _read_isoformat_component(tstr[pos : pos + 2], 2)
        pos += 2
        next_char = tstr[pos : pos + 1]
        if comp == 0:
            has_sep = next_char == ":"
        if not next_char or comp >= 2:
            break
        if has_sep and next_char != ":":
            raise ValueError(f"Invalid time separator: {next_char}")
        pos += 1 if has_sep else 0
    if pos < len_str:
        if tstr[pos] not in ".,":
            raise ValueError("Invalid microsecond separator")
        pos += 1
        if not tstr[pos:].isdigit():
            raise ValueError("Non-digit values in fraction")
        len_remainder = len_str - pos
        to_parse = 6 if len_remainder >= 6 else len_remainder
        time_comps[3] = int(tstr[pos : pos + to_parse])
        if to_parse < 6:
            time_comps[3] *= _FRACTION_CORRECTION[to_parse - 1]
    return time_comps


class _ParsedTime:
    """The parts of an ISO 8601 time: its fields, its zone, whether 24:00 made it the next
    day, and the message of the `ValueError` its fields or its zone's give, which CPython
    raises as it is. The message is kept rather than the error, which a function the error
    leaves would keep in turn (ADR-0070)."""

    def __init__(
        self,
        fields: list[int],
        zone: "timezone | None",
        next_day: bool,
        error: str | None,
    ) -> None:
        self.fields = fields
        self.zone = zone
        self.next_day = next_day
        self.error = error


def _parse_isoformat_time(tstr: str) -> _ParsedTime:
    # Format supported is HH[:MM[:SS[.fff[fff]]]][+HH:MM[:SS[.ffffff]]]
    len_str = len(tstr)
    if len_str < 2:
        raise ValueError("Isoformat time too short")
    if not tstr.isascii():
        raise ValueError("Invalid isoformat string")
    tz_pos = tstr.find("-") + 1 or tstr.find("+") + 1 or tstr.find("Z") + 1
    timestr = tstr[: tz_pos - 1] if tz_pos > 0 else tstr
    time_comps = _parse_hh_mm_ss_ff(timestr)
    became_next_day = False
    error: str | None = None
    if time_comps[0] == 24:
        if all(part == 0 for part in time_comps[1:]):
            time_comps[0] = 0
            became_next_day = True
        else:
            error = "minute, second, and microsecond must be 0 when hour is 24"
    tzi: timezone | None = None
    if tz_pos == len_str and tstr[-1] == "Z":
        tzi = timezone.utc
    elif tz_pos > 0:
        tzstr = tstr[tz_pos:]
        if len(tzstr) in (0, 1, 3) or tstr[tz_pos - 1] == "Z":
            raise ValueError("Malformed time zone string")
        tz_comps = _parse_hh_mm_ss_ff(tzstr)
        if all(part == 0 for part in tz_comps):
            tzi = timezone.utc
        else:
            tzsign = -1 if tstr[tz_pos - 1] == "-" else 1
            # The check of a time's fields bounds an offset to 24 hours too.
            try:
                _check_time_fields(tz_comps[0], tz_comps[1], tz_comps[2], tz_comps[3], 0)
            except ValueError as zone_error:
                return _ParsedTime(time_comps, None, became_next_day, str(zone_error))
            td = timedelta(
                hours=tz_comps[0],
                minutes=tz_comps[1],
                seconds=tz_comps[2],
                microseconds=tz_comps[3],
            )
            tzi = timezone(tzsign * td)
    return _ParsedTime(time_comps, tzi, became_next_day, error)


def _find_isoformat_datetime_separator(dtstr: str) -> int:
    # See the comment in _datetimemodule.c:_find_isoformat_datetime_separator
    len_dtstr = len(dtstr)
    if len_dtstr == 7:
        return 7
    date_separator = "-"
    week_indicator = "W"
    if dtstr[4] == date_separator:
        if dtstr[5] == week_indicator:
            if len_dtstr < 8:
                raise ValueError("Invalid ISO string")
            if len_dtstr > 8 and dtstr[8] == date_separator:
                if len_dtstr == 9:
                    raise ValueError("Invalid ISO string")
                if len_dtstr > 10 and dtstr[10] in "0123456789":
                    # In YYYY-Www-##, the separator is a hyphen at 8 or a digit at 10; a
                    # hyphen is far more likely, as CPython assumes, beyond what ISO 8601
                    # defines.
                    return 8
                return 10
            # YYYY-Www (8)
            return 8
        # YYYY-MM-DD (10)
        return 10
    if dtstr[4] == week_indicator:
        # YYYYWww (7) or YYYYWwwd (8)
        idx = 7
        while idx < len_dtstr:
            if dtstr[idx] not in "0123456789":
                break
            idx += 1
        if idx < 9:
            return idx
        if idx % 2 == 0:
            # If the index of the last number is even, it's YYYYWwwd
            return 7
        return 8
    # YYYYMMDD (8)
    return 8


class time:
    """Time with time zone.

    Constructors:

    __new__()

    Operators:

    __repr__, __str__
    __eq__, __le__, __lt__, __ge__, __gt__, __hash__

    Methods:

    strftime()
    isoformat()
    utcoffset()
    tzname()
    dst()

    Properties (readonly):
    hour, minute, second, microsecond, tzinfo, fold
    """

    min: "ClassVar[time]"
    max: "ClassVar[time]"
    resolution: "ClassVar[timedelta]"

    _hour: int
    _minute: int
    _second: int
    _microsecond: int
    _tzinfo: tzinfo | None
    _fold: int

    def __init__(
        self,
        hour: int = 0,
        minute: int = 0,
        second: int = 0,
        microsecond: int = 0,
        tzinfo: tzinfo | None = None,
        *,
        fold: int = 0,
    ) -> None:
        _check_time_fields(hour, minute, second, microsecond, fold)
        self._hour = hour
        self._minute = minute
        self._second = second
        self._microsecond = microsecond
        self._tzinfo = tzinfo
        self._fold = fold

    @classmethod
    def _made(
        cls,
        fields: tuple[int, int, int, int],
        zone: tzinfo | None,
        fold: int,
    ) -> "time":
        return cls(fields[0], fields[1], fields[2], fields[3], zone, fold=fold)

    @property
    def hour(self) -> int:
        """hour (0-23)"""
        return self._hour

    @property
    def minute(self) -> int:
        """minute (0-59)"""
        return self._minute

    @property
    def second(self) -> int:
        """second (0-59)"""
        return self._second

    @property
    def microsecond(self) -> int:
        """microsecond (0-999999)"""
        return self._microsecond

    @property
    def tzinfo(self) -> "tzinfo | None":
        """timezone info object"""
        return self._tzinfo

    @property
    def fold(self) -> int:
        return self._fold

    def __eq__(self, other: object) -> bool:
        if isinstance(other, time):
            return self._cmp(other, allow_mixed=True) == 0
        return False

    def __ne__(self, other: object) -> bool:
        return not self == other

    def __le__(self, other: "time") -> bool:
        return self._cmp(other) <= 0

    def __lt__(self, other: "time") -> bool:
        return self._cmp(other) < 0

    def __ge__(self, other: "time") -> bool:
        return self._cmp(other) >= 0

    def __gt__(self, other: "time") -> bool:
        return self._cmp(other) > 0

    def _cmp(self, other: "time", allow_mixed: bool = False) -> int:
        mytz = self._tzinfo
        ottz = other._tzinfo
        myoff: timedelta | None = None
        otoff: timedelta | None = None
        if mytz is ottz:
            base_compare = True
        else:
            myoff = self.utcoffset()
            otoff = other.utcoffset()
            base_compare = myoff == otoff
        if base_compare:
            return _cmp(
                (self._hour, self._minute, self._second, self._microsecond),
                (other._hour, other._minute, other._second, other._microsecond),
            )
        if myoff is None or otoff is None:
            if allow_mixed:
                return 2  # arbitrary non-zero value
            raise TypeError("can't compare offset-naive and offset-aware times")
        myhhmm = self._hour * 60 + self._minute - myoff // timedelta(minutes=1)
        othhmm = other._hour * 60 + other._minute - otoff // timedelta(minutes=1)
        return _cmp(
            (myhhmm, self._second, self._microsecond),
            (othhmm, other._second, other._microsecond),
        )

    def __hash__(self) -> int:
        """Hash."""
        tzoff = self.replace(fold=0).utcoffset() if self._fold else self.utcoffset()
        if not tzoff:  # zero or None
            return hash((self._hour, self._minute, self._second, self._microsecond))
        h, rest = divmod(
            timedelta(hours=self.hour, minutes=self.minute) - tzoff, timedelta(hours=1)
        )
        m = rest // timedelta(minutes=1)
        if 0 <= h < 24:
            return hash(time(h, m, self.second, self.microsecond))
        return hash((h, m, self.second, self.microsecond))

    def _tzstr(self) -> str:
        """Return formatted timezone offset (+xx:xx) or an empty string."""
        return _format_offset(self.utcoffset())

    def __repr__(self) -> str:
        """Convert to formal string, for repr()."""
        if self._microsecond != 0:
            s = f", {self._second}, {self._microsecond}"
        elif self._second != 0:
            s = f", {self._second}"
        else:
            s = ""
        s = f"{_type_name(self)}({self._hour}, {self._minute}{s})"
        if self._tzinfo is not None:
            s = s[:-1] + f", tzinfo={self._tzinfo!r})"
        if self._fold:
            s = s[:-1] + ", fold=1)"
        return s

    def isoformat(self, timespec: str = "auto") -> str:
        """Return the time formatted according to ISO.

        The full format is 'HH:MM:SS.mmmmmm+zz:zz'. By default, the fractional
        part is omitted if self.microsecond == 0.

        The optional argument timespec specifies the number of additional
        terms of the time to include. Valid options are 'auto', 'hours',
        'minutes', 'seconds', 'milliseconds' and 'microseconds'.
        """
        s = _format_time(self._hour, self._minute, self._second, self._microsecond, timespec)
        return s + self._tzstr()

    def __str__(self) -> str:
        return self.isoformat()

    @classmethod
    def fromisoformat(cls, time_string: str, /) -> "time":
        """Construct a time from a string in one of the ISO 8601 formats."""
        # The spec actually requires that time-only ISO 8601 strings start with
        # T, but the extended format allows this to be omitted as long as there
        # is no ambiguity with date strings.
        text = time_string[1:] if time_string[:1] == "T" else time_string
        try:
            parsed = _parse_isoformat_time(text)
        except ValueError:
            raise ValueError(f"Invalid isoformat string: {time_string!r}")
        if parsed.error is not None:
            raise ValueError(parsed.error)
        fields = parsed.fields
        return cls._made((fields[0], fields[1], fields[2], fields[3]), parsed.zone, 0)

    @classmethod
    def strptime(cls, date_string: str, format: str, /) -> "time":
        """Parse string according to the given time format (like time.strptime())."""
        # Python 3.14's, which a program reads from that floor (LIB-32).
        import _strptime

        parsed = _strptime.strptime(date_string, format)
        zone: timezone | None = None
        offset = parsed.gmtoff
        if offset is not None:
            delta = timedelta(seconds=offset, microseconds=parsed.gmtoff_fraction)
            name = parsed.tzname
            zone = timezone(delta) if name is None else timezone(delta, name)
        return cls._made((parsed.hour, parsed.minute, parsed.second, parsed.fraction), zone, 0)

    def strftime(self, format: str) -> str:
        """Format using strftime().  The date part of the timestamp passed
        to underlying strftime should not be used.
        """
        # The year must be >= 1000 else Python's strftime implementation
        # can raise a bogus exception.
        timetuple = _time.struct_time(
            (1900, 1, 1, self._hour, self._minute, self._second, 0, 1, -1)
        )
        return _wrap_strftime(
            format, timetuple, self._microsecond, (self.utcoffset(), self.tzname())
        )

    def __format__(self, fmt: str, /) -> str:
        if len(fmt) != 0:
            return self.strftime(fmt)
        return str(self)

    def utcoffset(self) -> timedelta | None:
        """Return the timezone offset as timedelta, positive east of UTC
        (negative west of UTC)."""
        zone = self._tzinfo
        if zone is None:
            return None
        offset = zone.utcoffset(None)
        _check_utc_offset(offset)
        return offset

    def tzname(self) -> str | None:
        """Return the timezone name.

        Note that the name is 100% informational -- there's no requirement that
        it mean anything in particular. For example, "GMT", "UTC", "-500",
        "-5:00", "EDT", "US/Eastern", "America/New York" are all valid replies.
        """
        zone = self._tzinfo
        if zone is None:
            return None
        return zone.tzname(None)

    def dst(self) -> timedelta | None:
        """Return 0 if DST is not in effect, or the DST offset (as timedelta
        positive eastward) if DST is in effect.

        This is purely informational; the DST offset has already been added to
        the UTC offset returned by utcoffset() if applicable, so there's no
        need to consult dst() unless you're interested in displaying the DST
        info.
        """
        zone = self._tzinfo
        if zone is None:
            return None
        offset = zone.dst(None)
        _check_utc_offset(offset)
        return offset

    def replace(
        self,
        hour: int | None = None,
        minute: int | None = None,
        second: int | None = None,
        microsecond: int | None = None,
        tzinfo: "tzinfo | None | bool" = True,
        *,
        fold: int | None = None,
    ) -> "time":
        """Return a new time with new values for the specified fields."""
        zone = self._tzinfo if isinstance(tzinfo, bool) else tzinfo
        return self._made(
            (
                self._hour if hour is None else hour,
                self._minute if minute is None else minute,
                self._second if second is None else second,
                self._microsecond if microsecond is None else microsecond,
            ),
            zone,
            self._fold if fold is None else fold,
        )



class datetime(date):
    """datetime(year, month, day[, hour[, minute[, second[, microsecond[,tzinfo]]]]])

    The year, month and day arguments are required. tzinfo may be None, or an
    instance of a tzinfo subclass. The remaining arguments may be ints.
    """

    min: "ClassVar[datetime]"
    max: "ClassVar[datetime]"
    resolution: "ClassVar[timedelta]"

    _hour: int
    _minute: int
    _second: int
    _microsecond: int
    _tzinfo: tzinfo | None
    _fold: int

    def __init__(
        self,
        year: int,
        month: int,
        day: int,
        hour: int = 0,
        minute: int = 0,
        second: int = 0,
        microsecond: int = 0,
        tzinfo: tzinfo | None = None,
        *,
        fold: int = 0,
    ) -> None:
        _check_date_fields(year, month, day)
        _check_time_fields(hour, minute, second, microsecond, fold)
        self._year = year
        self._month = month
        self._day = day
        self._hour = hour
        self._minute = minute
        self._second = second
        self._microsecond = microsecond
        self._tzinfo = tzinfo
        self._fold = fold

    @classmethod
    def _made(cls, year: int, month: int, day: int) -> "datetime":
        return cls(year, month, day)

    @classmethod
    def _made_fully(
        cls,
        fields: tuple[int, int, int, int, int, int, int],
        zone: tzinfo | None,
        fold: int,
    ) -> "datetime":
        return cls(
            fields[0], fields[1], fields[2], fields[3], fields[4], fields[5], fields[6], zone,
            fold=fold,
        )

    @property
    def hour(self) -> int:
        """hour (0-23)"""
        return self._hour

    @property
    def minute(self) -> int:
        """minute (0-59)"""
        return self._minute

    @property
    def second(self) -> int:
        """second (0-59)"""
        return self._second

    @property
    def microsecond(self) -> int:
        """microsecond (0-999999)"""
        return self._microsecond

    @property
    def tzinfo(self) -> "tzinfo | None":
        """timezone info object"""
        return self._tzinfo

    @property
    def fold(self) -> int:
        return self._fold

    def _fields(self) -> tuple[int, int, int, int, int, int, int]:
        return (
            self._year,
            self._month,
            self._day,
            self._hour,
            self._minute,
            self._second,
            self._microsecond,
        )

    @classmethod
    def _fromtimestamp(cls, t: int | float, utc: bool, tz: "tzinfo | None") -> "datetime":
        """Construct a datetime from a POSIX timestamp (like time.time()).

        A timezone info object may be passed in as well.
        """
        frac, whole = _math.modf(float(t)) if isinstance(t, float) else (0.0, float(t))
        us = round(frac * 1e6)
        seconds = int(whole)
        if us >= 1000000:
            seconds += 1
            us -= 1000000
        elif us < 0:
            seconds -= 1
            us += 1000000
        converter = _time.gmtime if utc else _time.localtime
        parts = converter(seconds)
        ss = min(parts.tm_sec, 59)  # clamp out leap seconds if the platform has them
        result = cls._made_fully(
            (parts.tm_year, parts.tm_mon, parts.tm_mday, parts.tm_hour, parts.tm_min, ss, us),
            tz,
            0,
        )
        if tz is None and not utc:
            # As of version 2015f max fold in IANA database is
            # 23 hours at 1969-09-30 13:00:00 in Kwajalein.
            # Let's probe 24 hours in the past to detect a transition:
            max_fold_seconds = 24 * 3600
            before = converter(seconds - max_fold_seconds)
            probe1 = cls._made_fully(
                (
                    before.tm_year, before.tm_mon, before.tm_mday, before.tm_hour,
                    before.tm_min, before.tm_sec, us,
                ),
                tz,
                0,
            )
            trans = result - probe1 - timedelta(0, max_fold_seconds)
            if trans.days < 0:
                after = converter(seconds + trans // timedelta(0, 1))
                probe2 = cls._made_fully(
                    (
                        after.tm_year, after.tm_mon, after.tm_mday, after.tm_hour,
                        after.tm_min, after.tm_sec, us,
                    ),
                    tz,
                    0,
                )
                if probe2 == result:
                    result._fold = 1
        elif tz is not None:
            result = tz.fromutc(result)
        return result

    @classmethod
    def fromtimestamp(cls, timestamp: int | float, tz: "tzinfo | None" = None) -> "datetime":
        """Construct a datetime from a POSIX timestamp (like time.time()).

        A timezone info object may be passed in as well.
        """
        return cls._fromtimestamp(timestamp, tz is not None, tz)

    @classmethod
    def utcfromtimestamp(cls, t: int | float, /) -> "datetime":
        """Construct a naive UTC datetime from a POSIX timestamp."""
        import warnings

        warnings.warn(
            "datetime.datetime.utcfromtimestamp() is deprecated and scheduled for removal in a "
            "future version. Use timezone-aware objects to represent datetimes in UTC: "
            "datetime.datetime.fromtimestamp(timestamp, datetime.UTC).",
            DeprecationWarning,
            stacklevel=2,
        )
        return cls._fromtimestamp(t, True, None)

    @classmethod
    def utcnow(cls) -> "datetime":
        "Construct a UTC datetime from time.time()."
        import warnings

        warnings.warn(
            "datetime.datetime.utcnow() is deprecated and scheduled for removal in a future "
            "version. Use timezone-aware objects to represent datetimes in UTC: "
            "datetime.datetime.now(datetime.UTC).",
            DeprecationWarning,
            stacklevel=2,
        )
        return cls._fromtimestamp(_time.time(), True, None)

    @classmethod
    def today(cls) -> "datetime":
        "Construct a datetime from time.time()."
        return cls.fromtimestamp(_time.time())

    @classmethod
    def fromordinal(cls, n: int, /) -> "datetime":
        """Construct a datetime from a proleptic Gregorian ordinal, at midnight."""
        if n < 1:
            raise ValueError("ordinal must be >= 1")
        y, m, d = _ord2ymd(n)
        return cls(y, m, d)

    @classmethod
    def fromisocalendar(cls, year: int, week: int, day: int) -> "datetime":
        """Construct a datetime from the ISO year, week number and weekday, at midnight."""
        y, m, d = _isoweek_to_gregorian(year, week, day)
        return cls(y, m, d)

    @classmethod
    def now(cls, tz: "tzinfo | None" = None) -> "datetime":
        "Construct a datetime from time.time() and optional time zone info."
        return cls.fromtimestamp(_time.time(), tz)

    @classmethod
    def combine(cls, date: date, time: time, tzinfo: "tzinfo | None | bool" = True) -> "datetime":
        "Construct a datetime from a given date and a given time."
        zone = time.tzinfo if isinstance(tzinfo, bool) else tzinfo
        return cls._made_fully(
            (
                date.year,
                date.month,
                date.day,
                time.hour,
                time.minute,
                time.second,
                time.microsecond,
            ),
            zone,
            time.fold,
        )

    @classmethod
    def fromisoformat(cls, date_string: str, /) -> "datetime":
        """Construct a datetime from a string in one of the ISO 8601 formats."""
        if len(date_string) < 7:
            raise ValueError(f"Invalid isoformat string: {date_string!r}")
        # Split this at the separator
        try:
            separator_location = _find_isoformat_datetime_separator(date_string)
            dstr = date_string[0:separator_location]
            tstr = date_string[(separator_location + 1) :]
            y, m, d = _parse_isoformat_date(dstr)
        except ValueError:
            raise ValueError(f"Invalid isoformat string: {date_string!r}")
        fields = [0, 0, 0, 0]
        zone: timezone | None = None
        if tstr:
            try:
                parsed = _parse_isoformat_time(tstr)
            except ValueError:
                raise ValueError(f"Invalid isoformat string: {date_string!r}")
            if parsed.error is not None:
                raise ValueError(parsed.error)
            fields = parsed.fields
            zone = parsed.zone
            # 24:00 is midnight of the next day, of a valid date only.
            if parsed.next_day and 1 <= m <= 12 and d <= _days_in_month(y, m):
                if d < _days_in_month(y, m):
                    d += 1
                else:
                    if m < 12:
                        m += 1
                    else:
                        m = 1
                        y += 1
                    d = 1
        return cls._made_fully((y, m, d, fields[0], fields[1], fields[2], fields[3]), zone, 0)

    @classmethod
    def strptime(cls, date_string: str, format: str, /) -> "datetime":
        "string, format -> new datetime parsed from a string (like time.strptime())."
        # `_strptime` computes dates with this module, so it is imported here.
        import _strptime

        parsed = _strptime.strptime(date_string, format)
        zone: timezone | None = None
        offset = parsed.gmtoff
        if offset is not None:
            delta = timedelta(seconds=offset, microseconds=parsed.gmtoff_fraction)
            name = parsed.tzname
            zone = timezone(delta) if name is None else timezone(delta, name)
        fields = (
            parsed.year,
            parsed.month,
            parsed.day,
            parsed.hour,
            parsed.minute,
            parsed.second,
            parsed.fraction,
        )
        return cls._made_fully(fields, zone, 0)

    def timetuple(self) -> _time.struct_time:
        "Return local time tuple compatible with time.localtime()."
        dst = self.dst()
        if dst is None:
            dstflag = -1
        elif dst:
            dstflag = 1
        else:
            dstflag = 0
        return _build_struct_time(
            self._year, self._month, self._day, self._hour, self._minute, self._second, dstflag
        )

    def _mktime(self) -> int:
        """Return integer POSIX timestamp."""
        epoch = datetime(1970, 1, 1)
        max_fold_seconds = 24 * 3600
        t = (self - epoch) // timedelta(0, 1)

        def local(u: int) -> int:
            parts = _time.localtime(u)
            moment = datetime(
                parts.tm_year, parts.tm_mon, parts.tm_mday, parts.tm_hour, parts.tm_min,
                parts.tm_sec,
            )
            return (moment - epoch) // timedelta(0, 1)

        # Our goal is to solve t = local(u) for u.
        a = local(t) - t
        u1 = t - a
        t1 = local(u1)
        b = 0
        if t1 == t:
            # We found one solution, but it may not be the one we need.
            # Look for an earlier solution (if `fold` is 0), or a
            # later one (if `fold` is 1).
            u2 = u1 + (max_fold_seconds if self._fold else -max_fold_seconds)
            b = local(u2) - u2
            if a == b:
                return u1
        else:
            b = t1 - u1
        u2 = t - b
        t2 = local(u2)
        if t2 == t:
            return u2
        if t1 == t:
            return u1
        # We have found both offsets a and b, but neither t - a nor t - b is
        # a solution.  This means t is in the gap.
        return min(u1, u2) if self._fold else max(u1, u2)

    def timestamp(self) -> float:
        "Return POSIX timestamp as float"
        if self._tzinfo is None:
            s = self._mktime()
            return s + self._microsecond / 1e6
        return (self - _EPOCH).total_seconds()

    def utctimetuple(self) -> _time.struct_time:
        "Return UTC time tuple compatible with time.gmtime()."
        offset = self.utcoffset()
        moment = self
        if offset:
            moment = moment - offset
        return _build_struct_time(
            moment.year, moment.month, moment.day, moment.hour, moment.minute, moment.second, 0
        )

    def date(self) -> date:
        "Return the date part."
        return date(self._year, self._month, self._day)

    def time(self) -> time:
        "Return the time part, with tzinfo None."
        return time(self._hour, self._minute, self._second, self._microsecond, fold=self._fold)

    def timetz(self) -> time:
        "Return the time part, with same tzinfo."
        return time(
            self._hour, self._minute, self._second, self._microsecond, self._tzinfo,
            fold=self._fold,
        )

    def replace(
        self,
        year: int | None = None,
        month: int | None = None,
        day: int | None = None,
        hour: int | None = None,
        minute: int | None = None,
        second: int | None = None,
        microsecond: int | None = None,
        tzinfo: "tzinfo | None | bool" = True,
        *,
        fold: int | None = None,
    ) -> "datetime":
        """Return a new datetime with new values for the specified fields."""
        zone = self._tzinfo if isinstance(tzinfo, bool) else tzinfo
        return self._made_fully(
            (
                self._year if year is None else year,
                self._month if month is None else month,
                self._day if day is None else day,
                self._hour if hour is None else hour,
                self._minute if minute is None else minute,
                self._second if second is None else second,
                self._microsecond if microsecond is None else microsecond,
            ),
            zone,
            self._fold if fold is None else fold,
        )

    def _local_timezone(self) -> "timezone":
        if self._tzinfo is None:
            ts = self._mktime()
            # Detect gap
            ts2 = self.replace(fold=1 - self._fold)._mktime()
            if ts2 != ts:  # This happens in a gap or a fold
                if (ts2 > ts) == bool(self._fold):
                    ts = ts2
        else:
            ts = (self - _EPOCH) // timedelta(seconds=1)
        localtm = _time.localtime(ts)
        gmtoff = localtm.tm_gmtoff
        return timezone(timedelta(seconds=0 if gmtoff is None else gmtoff), localtm.tm_zone)

    def astimezone(self, tz: "tzinfo | None" = None) -> "datetime":
        zone: tzinfo
        if tz is None:
            zone = self._local_timezone()
        else:
            zone = tz
        mytz = self._tzinfo
        if mytz is None:
            mytz = self._local_timezone()
            myoffset = mytz.utcoffset(self)
        else:
            myoffset = mytz.utcoffset(self)
            if myoffset is None:
                mytz = self.replace(tzinfo=None)._local_timezone()
                myoffset = mytz.utcoffset(self)
        if zone is mytz:
            return self
        # Convert self to UTC, and attach the new time zone object.
        shifted = self if myoffset is None else self - myoffset
        utc = shifted.replace(tzinfo=zone)
        # Convert from UTC to tz's local time.
        converted: Any = zone.fromutc(utc)
        return converted

    # Ways to produce a string.

    def ctime(self) -> str:
        "Return ctime() style string."
        weekday = self.toordinal() % 7 or 7
        return (
            f"{_DAYNAMES[weekday]} {_MONTHNAMES[self._month]} {self._day:2d} "
            f"{self._hour:02d}:{self._minute:02d}:{self._second:02d} {self._year:04d}"
        )

    def isoformat(self, sep: str = "T", timespec: str = "auto") -> str:
        """Return the time formatted according to ISO.

        The full format looks like 'YYYY-MM-DD HH:MM:SS.mmmmmm'.
        By default, the fractional part is omitted if self.microsecond == 0.

        If self.tzinfo is not None, the UTC offset is also attached, giving
        giving a full format of 'YYYY-MM-DD HH:MM:SS.mmmmmm+HH:MM'.

        Optional argument sep specifies the separator between date and
        time, default 'T'.

        The optional argument timespec specifies the number of additional
        terms of the time to include. Valid options are 'auto', 'hours',
        'minutes', 'seconds', 'milliseconds' and 'microseconds'.
        """
        s = f"{self._year:04d}-{self._month:02d}-{self._day:02d}{sep}" + _format_time(
            self._hour, self._minute, self._second, self._microsecond, timespec
        )
        return s + _format_offset(self.utcoffset())

    def __repr__(self) -> str:
        """Convert to formal string, for repr()."""
        parts = [
            self._year,
            self._month,
            self._day,
            self._hour,
            self._minute,
            self._second,
            self._microsecond,
        ]
        if parts[-1] == 0:
            del parts[-1]
        if parts[-1] == 0:
            del parts[-1]
        s = f"{_type_name(self)}({', '.join(str(part) for part in parts)})"
        if self._tzinfo is not None:
            s = s[:-1] + f", tzinfo={self._tzinfo!r})"
        if self._fold:
            s = s[:-1] + ", fold=1)"
        return s

    def __str__(self) -> str:
        "Convert to string, for str()."
        return self.isoformat(sep=" ")

    def strftime(self, format: str) -> str:
        return _wrap_strftime(
            format, self.timetuple(), self._microsecond, (self.utcoffset(), self.tzname())
        )

    def utcoffset(self) -> timedelta | None:
        """Return the timezone offset as timedelta positive east of UTC (negative west of
        UTC)."""
        zone = self._tzinfo
        if zone is None:
            return None
        offset = zone.utcoffset(self)
        _check_utc_offset(offset)
        return offset

    def tzname(self) -> str | None:
        """Return the timezone name.

        Note that the name is 100% informational -- there's no requirement that
        it mean anything in particular. For example, "GMT", "UTC", "-500",
        "-5:00", "EDT", "US/Eastern", "America/New York" are all valid replies.
        """
        zone = self._tzinfo
        if zone is None:
            return None
        return zone.tzname(self)

    def dst(self) -> timedelta | None:
        """Return 0 if DST is not in effect, or the DST offset (as timedelta
        positive eastward) if DST is in effect.

        This is purely informational; the DST offset has already been added to
        the UTC offset returned by utcoffset() if applicable, so there's no
        need to consult dst() unless you're interested in displaying the DST
        info.
        """
        zone = self._tzinfo
        if zone is None:
            return None
        offset = zone.dst(self)
        _check_utc_offset(offset)
        return offset

    # Comparisons of datetime objects with other.

    def __eq__(self, other: object) -> bool:
        if isinstance(other, datetime):
            return self._cmp_datetime(other, True) == 0
        return False

    def __ne__(self, other: object) -> bool:
        return not self == other

    def _order(self, other: date, operator: str) -> int:
        if not isinstance(other, datetime):
            raise TypeError(
                f"'{operator}' not supported between instances of '{_type_name(self)}' and "
                f"'{_type_name(other)}'"
            )
        return self._cmp_datetime(other, False)

    def _cmp_datetime(self, other: "datetime", allow_mixed: bool) -> int:
        mytz = self._tzinfo
        ottz = other._tzinfo
        myoff: timedelta | None = None
        otoff: timedelta | None = None
        if mytz is ottz:
            base_compare = True
        else:
            myoff = self.utcoffset()
            otoff = other.utcoffset()
            # Assume that allow_mixed means that we are called from __eq__
            if allow_mixed:
                if myoff != self.replace(fold=1 - self._fold).utcoffset():
                    return 2
                if otoff != other.replace(fold=1 - other._fold).utcoffset():
                    return 2
            base_compare = myoff == otoff
        if base_compare:
            return _cmp(self._fields(), other._fields())
        if myoff is None or otoff is None:
            if allow_mixed:
                return 2  # arbitrary non-zero value
            raise TypeError("can't compare offset-naive and offset-aware datetimes")
        diff = self._subtract(other)  # this will take offsets into account
        if diff.days < 0:
            return -1
        return 1 if diff else 0

    def __add__(self, other: timedelta) -> "datetime":
        "Add a datetime and a timedelta."
        delta = timedelta(
            self.toordinal(),
            hours=self._hour,
            minutes=self._minute,
            seconds=self._second,
            microseconds=self._microsecond,
        )
        delta += other
        hour, rem = divmod(delta.seconds, 3600)
        minute, second = divmod(rem, 60)
        if 0 < delta.days <= _MAXORDINAL:
            y, m, d = _ord2ymd(delta.days)
            return self._made_fully(
                (y, m, d, hour, minute, second, delta.microseconds), self._tzinfo, 0
            )
        raise OverflowError("date value out of range")

    def __radd__(self, other: timedelta) -> "datetime":
        return self + other

    @overload
    def __sub__(self, other: timedelta) -> "datetime": ...
    @overload
    def __sub__(self, other: "datetime") -> timedelta: ...
    def __sub__(self, other: "timedelta | date") -> "datetime | timedelta":
        "Subtract two datetimes, or a datetime and a timedelta."
        if isinstance(other, timedelta):
            return self + -other
        if isinstance(other, datetime):
            return self._subtract(other)
        raise _unsupported("-", self, other)

    def _subtract(self, other: "datetime") -> timedelta:
        days1 = self.toordinal()
        days2 = other.toordinal()
        secs1 = self._second + self._minute * 60 + self._hour * 3600
        secs2 = other._second + other._minute * 60 + other._hour * 3600
        base = timedelta(
            days1 - days2, secs1 - secs2, self._microsecond - other._microsecond
        )
        if self._tzinfo is other._tzinfo:
            return base
        myoff = self.utcoffset()
        otoff = other.utcoffset()
        if myoff == otoff:
            return base
        if myoff is None or otoff is None:
            raise TypeError("can't subtract offset-naive and offset-aware datetimes")
        return base + otoff - myoff

    def __hash__(self) -> int:
        t = self.replace(fold=0) if self._fold else self
        tzoff = t.utcoffset()
        if tzoff is None:
            return hash(t._fields())
        days = _ymd2ord(self.year, self.month, self.day)
        seconds = self.hour * 3600 + self.minute * 60 + self.second
        return hash(timedelta(days, seconds, self.microsecond) - tzoff)



class timezone(tzinfo):
    """Fixed offset from UTC implementation of tzinfo."""

    utc: "ClassVar[timezone]"
    min: "ClassVar[timezone]"
    max: "ClassVar[timezone]"

    _offset: timedelta
    _name: str | None

    def __init__(self, offset: timedelta, name: str | None = None) -> None:
        if not timezone._minoffset <= offset <= timezone._maxoffset:
            raise ValueError(
                "offset must be a timedelta strictly between -timedelta(hours=24) and "
                f"timedelta(hours=24), not {offset!r}"
            )
        self._offset = offset
        self._name = name

    _maxoffset: "ClassVar[timedelta]"
    _minoffset: "ClassVar[timedelta]"

    def __eq__(self, other: object) -> bool:
        if isinstance(other, timezone):
            return self._offset == other._offset
        return False

    def __ne__(self, other: object) -> bool:
        return not self == other

    def __hash__(self) -> int:
        return hash(self._offset)

    def __repr__(self) -> str:
        """Convert to formal string, for repr()."""
        # CPython gives `timezone.utc` itself for a zero offset without a name.
        if self._name is None and not self._offset:
            return "datetime.timezone.utc"
        if self._name is None:
            return f"{_type_name(self)}({self._offset!r})"
        return f"{_type_name(self)}({self._offset!r}, {self._name!r})"

    def __str__(self) -> str:
        return self.tzname(None)

    def utcoffset(self, dt: "datetime | None", /) -> timedelta:
        return self._offset

    def tzname(self, dt: "datetime | None", /) -> str:
        if self._name is None:
            return self._name_from_offset(self._offset)
        return self._name

    def dst(self, dt: "datetime | None", /) -> None:
        return None

    def fromutc(self, dt: datetime, /) -> datetime:
        if dt.tzinfo is not self:
            raise ValueError("fromutc: dt.tzinfo is not self")
        return dt + self._offset

    @staticmethod
    def _name_from_offset(delta: timedelta) -> str:
        if not delta:
            return "UTC"
        if delta < timedelta(0):
            sign = "-"
            delta = -delta
        else:
            sign = "+"
        hours, rest = divmod(delta, timedelta(hours=1))
        minutes, rest = divmod(rest, timedelta(minutes=1))
        seconds = rest.seconds
        microseconds = rest.microseconds
        if microseconds:
            return f"UTC{sign}{hours:02d}:{minutes:02d}:{seconds:02d}.{microseconds:06d}"
        if seconds:
            return f"UTC{sign}{hours:02d}:{minutes:02d}:{seconds:02d}"
        return f"UTC{sign}{hours:02d}:{minutes:02d}"


timezone._maxoffset = timedelta(hours=24, microseconds=-1)
timezone._minoffset = -timezone._maxoffset
UTC = timezone(timedelta(0))
timezone.utc = UTC
timezone.min = timezone(-timedelta(hours=23, minutes=59))
timezone.max = timezone(timedelta(hours=23, minutes=59))
_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)

# The classes' bounds, made once every class they call is defined.
date.min = date(1, 1, 1)
date.max = date(9999, 12, 31)
date.resolution = timedelta(days=1)
time.min = time(0, 0, 0)
time.max = time(23, 59, 59, 999999)
time.resolution = timedelta(microseconds=1)
datetime.min = datetime(1, 1, 1)
datetime.max = datetime(9999, 12, 31, 23, 59, 59, 999999)
datetime.resolution = timedelta(microseconds=1)
