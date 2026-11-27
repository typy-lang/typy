"""Time access and conversions.

The clocks, sleeping and the calendar of the system come from the private module `_typy`;
a time tuple is a `struct_time` or a tuple of nine integers, as in CPython's `time` module.
"""

import _typy

_DAYS: tuple[str, ...] = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
_MONTHS: tuple[str, ...] = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
# The nine fields of a time tuple, as typeshed names its type.
type _TimeTuple = tuple[int, int, int, int, int, int, int, int, int]
_NAMES: tuple[str, ...] = (
    "tm_year",
    "tm_mon",
    "tm_mday",
    "tm_hour",
    "tm_min",
    "tm_sec",
    "tm_wday",
    "tm_yday",
    "tm_isdst",
)


class struct_time:
    """The time value as returned by gmtime() and localtime(), and accepted by asctime(),
    mktime() and strftime(): a sequence of nine integers with a name for each."""

    def __init__(self, sequence: tuple[int, ...], /) -> None:
        if len(sequence) < 9:
            raise TypeError(
                "time.struct_time() takes an at least 9-sequence "
                f"({len(sequence)}-sequence given)"
            )
        if len(sequence) > 11:
            raise TypeError(
                "time.struct_time() takes an at most 11-sequence "
                f"({len(sequence)}-sequence given)"
            )
        self._fields: list[int] = list(sequence[:9])
        self._zone: str | None = None
        self._offset: int | None = sequence[10] if len(sequence) == 11 else None

    @property
    def tm_year(self) -> int:
        return self._fields[0]

    @property
    def tm_mon(self) -> int:
        return self._fields[1]

    @property
    def tm_mday(self) -> int:
        return self._fields[2]

    @property
    def tm_hour(self) -> int:
        return self._fields[3]

    @property
    def tm_min(self) -> int:
        return self._fields[4]

    @property
    def tm_sec(self) -> int:
        return self._fields[5]

    @property
    def tm_wday(self) -> int:
        return self._fields[6]

    @property
    def tm_yday(self) -> int:
        return self._fields[7]

    @property
    def tm_isdst(self) -> int:
        return self._fields[8]

    @property
    def tm_zone(self) -> str | None:
        return self._zone

    @property
    def tm_gmtoff(self) -> int | None:
        return self._offset

    def __len__(self) -> int:
        return 9

    def __getitem__(self, index: int) -> int:
        if not -9 <= index < 9:
            raise IndexError("tuple index out of range")
        return self._fields[index]

    def __iter__(self) -> "_Fields":
        return _Fields(self._fields)

    def __eq__(self, other: object) -> bool:
        if isinstance(other, struct_time):
            return self._fields == other._fields
        if isinstance(other, tuple):
            return tuple(self._fields) == other
        return False

    def __hash__(self) -> int:
        return hash(tuple(self._fields))

    def __repr__(self) -> str:
        shown = ", ".join([f"{name}={value}" for name, value in zip(_NAMES, self._fields)])
        return f"time.struct_time({shown})"


class _Fields:
    """An iterator of the fields of a `struct_time`."""

    def __init__(self, fields: list[int]) -> None:
        self._fields = fields
        self._next = 0

    def __iter__(self) -> "_Fields":
        return self

    def __next__(self) -> int:
        if self._next == len(self._fields):
            raise StopIteration
        self._next += 1
        return self._fields[self._next - 1]


def _seconds(value: float | int | None) -> float:
    """Returns a time in seconds as a `float`: now for `None`."""
    if value is None:
        return _typy.clock(0)
    if isinstance(value, float):
        return value
    return float(value)


def _made(fields: list[int], zone: str) -> struct_time:
    """Returns the `struct_time` of the ten fields `_typy` gives and the zone's name."""
    made = struct_time(tuple(fields[:9]))
    made._zone = zone
    made._offset = fields[9]
    return made


def _fields_of(time_tuple: struct_time | _TimeTuple) -> list[int]:
    """Returns the nine fields of a time tuple."""
    if isinstance(time_tuple, struct_time):
        return list(time_tuple._fields)
    return list(time_tuple)


def time() -> float:
    return _typy.clock(0)


def time_ns() -> int:
    return _typy.clock_ns(0)


def monotonic() -> float:
    return _typy.clock(1)


def monotonic_ns() -> int:
    return _typy.clock_ns(1)


def perf_counter() -> float:
    return _typy.clock(1)


def perf_counter_ns() -> int:
    return _typy.clock_ns(1)


def process_time() -> float:
    return _typy.clock(2)


def process_time_ns() -> int:
    return _typy.clock_ns(2)


def thread_time() -> float:
    return _typy.clock(3)


def thread_time_ns() -> int:
    return _typy.clock_ns(3)


def sleep(seconds: float | int, /) -> None:
    _typy.sleep(_seconds(seconds))


def gmtime(seconds: float | int | None = None, /) -> struct_time:
    when = _seconds(seconds)
    return _made(_typy.broken_down(when, False), _typy.zone_of(when, False))


def localtime(seconds: float | int | None = None, /) -> struct_time:
    when = _seconds(seconds)
    return _made(_typy.broken_down(when, True), _typy.zone_of(when, True))


def mktime(time_tuple: struct_time | _TimeTuple, /) -> float:
    return _typy.mktime(_fields_of(time_tuple))


def strftime(format: str, time_tuple: struct_time | _TimeTuple | None = None, /) -> str:
    if time_tuple is None:
        time_tuple = localtime()
    zone = ""
    offset = 0
    if isinstance(time_tuple, struct_time):
        zone = time_tuple._zone or ""
        offset = time_tuple._offset or 0
    return _typy.strftime(format, _fields_of(time_tuple), zone, offset)


def _checked(fields: list[int]) -> list[int]:
    """Returns the fields of a time tuple as `asctime` takes them, 0 the lowest month and day
    of the month, or CPython's `ValueError` for a field out of range."""
    if fields[1] == 0:
        fields[1] = 1
    elif not 1 <= fields[1] <= 12:
        raise ValueError("month out of range")
    if fields[2] == 0:
        fields[2] = 1
    elif not 0 <= fields[2] <= 31:
        raise ValueError("day of month out of range")
    if not 0 <= fields[3] <= 23:
        raise ValueError("hour out of range")
    if not 0 <= fields[4] <= 59:
        raise ValueError("minute out of range")
    if not 0 <= fields[5] <= 61:
        raise ValueError("seconds out of range")
    if (fields[6] + 1) % 7 < 0:
        raise ValueError("day of week out of range")
    if fields[7] == 0:
        fields[7] = 1
    elif not 1 <= fields[7] <= 366:
        raise ValueError("day of year out of range")
    return fields


def asctime(time_tuple: struct_time | _TimeTuple | None = None, /) -> str:
    if time_tuple is None:
        time_tuple = localtime()
    year, month, day, hour, minute, second, weekday, _, _ = _checked(
        _fields_of(time_tuple)
    )
    return (
        f"{_DAYS[weekday % 7]} {_MONTHS[month - 1]}{day:3d} "
        f"{hour:02d}:{minute:02d}:{second:02d} {year}"
    )


def ctime(seconds: float | int | None = None, /) -> str:
    return asctime(localtime(seconds))


def strptime(data_string: str, format: str = "%a %b %d %H:%M:%S %Y", /) -> struct_time:
    """Returns the time `data_string` gives by `format`, as CPython's `_strptime` reads it;
    raises `ValueError` for text that does not match the format."""
    # `_strptime` reads the time zone's names from this module, so it is imported here.
    import _strptime

    parsed = _strptime.strptime(data_string, format)
    made = struct_time(
        (
            parsed.year,
            parsed.month,
            parsed.day,
            parsed.hour,
            parsed.minute,
            parsed.second,
            parsed.weekday,
            parsed.julian,
            parsed.tz,
        )
    )
    made._zone = parsed.tzname
    made._offset = parsed.gmtoff
    return made


_zone_info = _typy.zone_info()
_zone_names = _typy.zone_names()
timezone: int = _zone_info[0]
altzone: int = _zone_info[1]
daylight: int = _zone_info[2]
tzname: tuple[str, str] = (_zone_names[0], _zone_names[1])


def tzset() -> None:
    """Reads the time zone of the environment variable `TZ` again, and sets `timezone`,
    `altzone`, `daylight` and `tzname` from it."""
    global timezone, altzone, daylight, tzname
    info = _typy.zone_info()
    names = _typy.zone_names()
    timezone = info[0]
    altzone = info[1]
    daylight = info[2]
    tzname = (names[0], names[1])
