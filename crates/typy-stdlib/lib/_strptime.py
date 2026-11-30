"""Reading a time from text by a format, for `time.strptime` and `datetime.strptime`
(LIB-35).

It is CPython's `_strptime` in typed Python. A program's time locale is the C locale, as
CPython's is until a program sets another, so the names of days, months and the half of
the day are English ones; the time zone's names are those `time.tzname` gives. `time` and
`datetime` import this module, so it reads the zone through `_typy` and computes dates
itself, with the errors `datetime.date` raises.
"""

from __future__ import annotations

import re

import _typy

__all__ = ["Parsed", "strptime"]

_WEEKDAYS_ABBREVIATED = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
_WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
_MONTHS_ABBREVIATED = [
    "",
    "jan",
    "feb",
    "mar",
    "apr",
    "may",
    "jun",
    "jul",
    "aug",
    "sep",
    "oct",
    "nov",
    "dec",
]
_MONTHS = [
    "",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
]
_AM_PM = ["am", "pm"]

# The formats of %c, %x, %X and %r in the C locale.
_DATE_TIME = "%a %b %d %H:%M:%S %Y"
_DATE = "%m/%d/%y"
_TIME = "%H:%M:%S"
_TIME_AM_PM = "%I:%M:%S %p"

_DAY = r"(?P<d>3[0-1]|[1-2]\d|0[1-9]|[1-9]| [1-9])"
_HOUR = r"(?P<H>2[0-3]|[0-1]\d|\d| \d)"
_HOUR12 = r"(?P<I>1[0-2]|0[1-9]|[1-9]| [1-9])"
_WEEK_OF_YEAR = r"(?P<U>5[0-3]|[0-4]\d|\d)"

_BASE: dict[str, str] = {
    "d": _DAY,
    "e": _DAY,
    "f": r"(?P<f>[0-9]{1,6})",
    "H": _HOUR,
    "k": _HOUR,
    "I": _HOUR12,
    "l": _HOUR12,
    "G": r"(?P<G>\d\d\d\d)",
    "j": r"(?P<j>36[0-6]|3[0-5]\d|[1-2]\d\d|0[1-9]\d|00[1-9]|[1-9]\d|0[1-9]|[1-9])",
    "m": r"(?P<m>1[0-2]|0[1-9]|[1-9])",
    "M": r"(?P<M>[0-5]\d|\d)",
    "S": r"(?P<S>6[0-1]|[0-5]\d|\d)",
    "U": _WEEK_OF_YEAR,
    "W": _WEEK_OF_YEAR.replace("U", "W"),
    "w": r"(?P<w>[0-6])",
    "u": r"(?P<u>[1-7])",
    "V": r"(?P<V>5[0-3]|0[1-9]|[1-4]\d|\d)",
    "y": r"(?P<y>\d\d)",
    "Y": r"(?P<Y>\d\d\d\d)",
    "z": r"(?P<z>([+-]\d\d:?[0-5]\d(:?[0-5]\d(\.\d{1,6})?)?)|(?-i:Z))?",
    ":z": r"(?P<colon_z>([+-]\d\d:[0-5]\d(:[0-5]\d(\.\d{1,6})?)?)|(?-i:Z))?",
    "n": r"\s*",
    "t": r"\s*",
    "%": "%",
    # The C locale writes no digits of its own, so %O directives read none.
    "OC": "",
    "Od": "",
    "Oe": "",
    "OH": "",
    "OI": "",
    "OM": "",
    "Om": "",
    "OS": "",
    "Ow": "",
    "Oy": "",
}

# A format compiled before; a few are kept, as CPython keeps them.
_CACHE_MAX_SIZE = 5

_DAYS_IN_MONTH = [-1, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
_DAYS_BEFORE_MONTH = [-1, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]


def _is_leap(year: int) -> bool:
    return year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)


def _days_before_year(year: int) -> int:
    before = year - 1
    return before * 365 + before // 4 - before // 100 + before // 400


def _days_in_month(year: int, month: int) -> int:
    if month == 2 and _is_leap(year):
        return 29
    return _DAYS_IN_MONTH[month]


def _check_date(year: int, month: int, day: int) -> None:
    """Raises the `ValueError` of `datetime.date` for a date that does not exist."""
    if not 1 <= year <= 9999:
        raise ValueError(f"year must be in 1..9999, not {year}")
    if not 1 <= month <= 12:
        raise ValueError(f"month must be in 1..12, not {month}")
    days = _days_in_month(year, month)
    if not 1 <= day <= days:
        raise ValueError(f"day {day} must be in range 1..{days} for month {month} in year {year}")


def _ordinal(year: int, month: int, day: int) -> int:
    """Returns the day number of a date, 1 for 1 January of year 1."""
    _check_date(year, month, day)
    before_month = _DAYS_BEFORE_MONTH[month] + (1 if month > 2 and _is_leap(year) else 0)
    return _days_before_year(year) + before_month + day


def _weekday(year: int, month: int, day: int) -> int:
    """Returns the day of the week of a date, 0 for Monday."""
    return (_ordinal(year, month, day) + 6) % 7


_DAYS_IN_400_YEARS = _days_before_year(401)
_DAYS_IN_100_YEARS = _days_before_year(101)
_DAYS_IN_4_YEARS = _days_before_year(5)


def _from_ordinal(number: int) -> tuple[int, int, int]:
    """Returns the year, the month and the day of a day number."""
    if number < 1:
        raise ValueError("ordinal must be >= 1")
    rest = number - 1
    four_hundreds, rest = divmod(rest, _DAYS_IN_400_YEARS)
    year = four_hundreds * 400 + 1
    hundreds, rest = divmod(rest, _DAYS_IN_100_YEARS)
    fours, rest = divmod(rest, _DAYS_IN_4_YEARS)
    ones, rest = divmod(rest, 365)
    year += hundreds * 100 + fours * 4 + ones
    if ones == 4 or hundreds == 4:
        made = (year - 1, 12, 31)
    else:
        leap = ones == 3 and (fours != 24 or hundreds == 3)
        month = (rest + 50) >> 5
        preceding = _DAYS_BEFORE_MONTH[month] + (1 if month > 2 and leap else 0)
        if preceding > rest:
            month -= 1
            preceding -= _DAYS_IN_MONTH[month] + (1 if month == 2 and leap else 0)
        made = (year, month, rest - preceding + 1)
    _check_date(made[0], made[1], made[2])
    return made


def _from_isocalendar(year: int, week: int, day: int) -> tuple[int, int, int]:
    """Returns the date of an ISO year, week and weekday, as `date.fromisocalendar` does."""
    if not 1 <= year <= 9999:
        raise ValueError(f"year must be in 1..9999, not {year}")
    if not 0 < week < 53:
        out_of_range = True
        if week == 53:
            first_weekday = _ordinal(year, 1, 1) % 7
            if first_weekday == 4 or (first_weekday == 3 and _is_leap(year)):
                out_of_range = False
        if out_of_range:
            raise ValueError(f"Invalid week: {week}")
    if not 0 < day < 8:
        raise ValueError(f"Invalid weekday: {day} (range is [1, 7])")
    first = _ordinal(year, 1, 1)
    first_weekday = (first + 6) % 7
    week_1_monday = first - first_weekday
    if first_weekday > 3:
        week_1_monday += 7
    return _from_ordinal(week_1_monday + (week - 1) * 7 + (day - 1))


def _zone() -> tuple[tuple[str, str], int]:
    """Returns the names of the time zone, as `time.tzname`, and `time.daylight`."""
    names = _typy.zone_names()
    return ((names[0], names[1]), _typy.zone_info()[2])


def _alternatives(names: list[str], directive: str) -> str:
    """Returns a regular expression of a group that matches one of `names`, the longest
    first, so a name is not matched where a longer one that starts with it is."""
    ordered = sorted(names, key=len, reverse=True)
    if all(name == "" for name in ordered):
        return ""
    return "(?P<" + directive + ">" + "|".join(re.escape(name) for name in ordered) + ")"


class _TimeRE:
    """The regular expression of each directive, for the time zone of the moment."""

    def __init__(self) -> None:
        self.tzname, self.daylight = _zone()
        no_saving = sorted({"utc", "gmt", self.tzname[0].lower()})
        has_saving: list[str] = []
        if self.daylight:
            has_saving = [self.tzname[1].lower()]
        self.timezone = (no_saving, has_saving)
        mapping = dict(_BASE)
        mapping["A"] = _alternatives(_WEEKDAYS, "A")
        mapping["a"] = _alternatives(_WEEKDAYS_ABBREVIATED, "a")
        mapping["B"] = _alternatives(_MONTHS[1:], "B")
        mapping["b"] = _alternatives(_MONTHS_ABBREVIATED[1:], "b")
        mapping["p"] = _alternatives(_AM_PM, "p")
        mapping["P"] = mapping["p"]
        mapping["Op"] = mapping["p"]
        mapping["Z"] = _alternatives(no_saving + has_saving, "Z")
        self.mapping = mapping
        self.compiled: dict[str, re.Pattern[str]] = {}
        mapping["D"] = self.pattern("%m/%d/%y")
        mapping["F"] = self.pattern("%Y-%m-%d")
        mapping["T"] = self.pattern("%H:%M:%S")
        mapping["R"] = self.pattern("%H:%M")
        mapping["r"] = self.pattern(_TIME_AM_PM)
        mapping["X"] = self.pattern(_TIME)
        mapping["x"] = self.pattern(_DATE)
        mapping["c"] = self.pattern(_DATE_TIME)

    def pattern(self, format: str) -> str:
        """Returns the regular expression of a format; raises `_BadDirective` for a
        directive it does not know."""
        format = re.sub(r"([\\.^$*+?\(\){}\[\]|])", r"\\\1", format)
        format = re.sub(r"\s+", r"\\s+", format)
        format = re.sub(r"'", "['\u02bc]", format)
        year_in_format = False
        day_in_format = False
        parts: list[str] = []
        last = 0
        for found in re.finditer(r"%[-_0^#]*[0-9]*([OE]?[:\\]?.?)", format):
            parts.append(format[last : found.start()])
            whole: str = found.group()
            directive = whole[1:]
            if directive in ("Y", "y", "G"):
                year_in_format = True
            elif directive == "d":
                day_in_format = True
            regex = self.mapping.get(directive)
            if regex is None:
                raise _BadDirective(directive)
            parts.append(regex)
            last = found.end()
        parts.append(format[last:])
        if not year_in_format and day_in_format:
            raise ValueError(
                "Day of month directive '%d' may not be used without a year directive. "
                "Parsing dates involving a day of month without a year is ambiguous and "
                "fails to parse leap day. Add a year to the input and format. "
                "See https://github.com/python/cpython/issues/70647."
            )
        return "".join(parts)

    def compile(self, format: str) -> re.Pattern[str]:
        """Returns the compiled regular expression of a format, kept for the next call."""
        compiled = self.compiled.get(format)
        if compiled is not None:
            return compiled
        made = re.compile(self.pattern(format), re.IGNORECASE)
        if len(self.compiled) > _CACHE_MAX_SIZE:
            self.compiled.clear()
        self.compiled[format] = made
        return made


class _BadDirective(Exception):
    """A directive a format names that no directive is."""

    def __init__(self, directive: str) -> None:
        super().__init__(directive)
        self.directive = directive


_cache: list[_TimeRE] = []


def _time_re() -> _TimeRE:
    """Returns the directives for the time zone of the moment, made again when it changed."""
    zone = _zone()
    if len(_cache) > 0 and (_cache[0].tzname, _cache[0].daylight) == zone:
        return _cache[0]
    made = _TimeRE()
    _cache.clear()
    _cache.append(made)
    return made


class Parsed:
    """What a time read from text gives: the fields of `time.struct_time`, the microseconds,
    and the time zone's name and offset when the text gives them."""

    def __init__(self) -> None:
        self.year = 1900
        self.month = 1
        self.day = 1
        self.hour = 0
        self.minute = 0
        self.second = 0
        self.weekday = 0
        self.julian = 1
        self.tz = -1
        self.tzname: str | None = None
        self.gmtoff: int | None = None
        self.fraction = 0
        self.gmtoff_fraction = 0


def _julian_from_week(year: int, week_of_year: int, day_of_week: int, starts_monday: bool) -> int:
    """Returns the day of the year of a week of the year and a day of the week, the week
    starting on Monday for %W and on Sunday for %U."""
    first_weekday = _weekday(year, 1, 1)
    if not starts_monday:
        first_weekday = (first_weekday + 1) % 7
        day_of_week = (day_of_week + 1) % 7
    week_0_length = (7 - first_weekday) % 7
    if week_of_year == 0:
        return 1 + day_of_week - first_weekday
    days_to_week = week_0_length + 7 * (week_of_year - 1)
    return 1 + days_to_week + day_of_week


def _offset(text: str, written: str) -> tuple[int, int]:
    """Returns the seconds and microseconds of an offset such as `+05:30` or `-0130`."""
    if text[3] == ":":
        text = text[:3] + text[4:]
        if len(text) > 5:
            if text[5] != ":":
                raise ValueError(f"Inconsistent use of : in {written}")
            text = text[:5] + text[6:]
    hours = int(text[1:3])
    minutes = int(text[3:5])
    seconds = int(text[5:7] or "0")
    offset = hours * 60 * 60 + minutes * 60 + seconds
    remainder = text[8:]
    fraction = int(remainder + "0" * (6 - len(remainder)))
    if text.startswith("-"):
        return (-offset, -fraction)
    return (offset, fraction)


def strptime(data_string: str, format: str) -> Parsed:
    """Returns the time `data_string` gives by `format`; raises `ValueError` for text that
    does not match it or a format no time is read by."""
    patterns = _time_re()
    try:
        compiled = patterns.compile(format)
    except _BadDirective as bad:
        directive = bad.directive.replace("\\s", "")
        if not directive:
            raise ValueError(f"stray % in format '{format}'") from None
        directive = directive.replace("\\", "", 1)
        raise ValueError(f"'{directive}' is a bad directive in format '{format}'") from None
    found = compiled.match(data_string)
    if found is None:
        raise ValueError(f"time data {data_string!r} does not match format {format!r}")
    if len(data_string) != found.end():
        rest = data_string[found.end() :]
        if "colon_z" in found.re.groupindex and found.group("colon_z") is not None and (
            rest[0] != ":"
        ):
            raise ValueError(f"Missing colon in %:z before '{rest}', got '{data_string}'")
        raise ValueError(f"unconverted data remains: {rest}")
    return _fields(found, patterns)


def _fields(found: re.Match[str], patterns: _TimeRE) -> Parsed:
    """Returns the time the groups of a match give."""
    parsed = Parsed()
    iso_year: int | None = None
    year: int | None = None
    month = 1
    day = 1
    weekday: int | None = None
    julian: int | None = None
    iso_week: int | None = None
    week_of_year: int | None = None
    week_starts_monday = False
    groups: dict[str, str | None] = {}
    for name, value in found.groupdict().items():
        groups[name] = value
    for key, value in groups.items():
        if value is None:
            continue
        if key == "y":
            short = int(value)
            if "C" in groups:
                short += int(groups["C"] or "0") * 100
            elif short <= 68:
                short += 2000
            else:
                short += 1900
            year = short
        elif key == "Y":
            year = int(value)
        elif key == "G":
            iso_year = int(value)
        elif key == "m":
            month = int(value)
        elif key == "B":
            month = _MONTHS.index(value.lower())
        elif key == "b":
            month = _MONTHS_ABBREVIATED.index(value.lower())
        elif key == "d":
            day = int(value)
        elif key == "H":
            parsed.hour = int(value)
        elif key == "I":
            hour = int(value)
            ampm = (groups.get("p") or "").lower()
            if ampm == _AM_PM[1]:
                if hour != 12:
                    hour += 12
            elif hour == 12:
                hour = 0
            parsed.hour = hour
        elif key == "M":
            parsed.minute = int(value)
        elif key == "S":
            parsed.second = int(value)
        elif key == "f":
            parsed.fraction = int(value + "0" * (6 - len(value)))
        elif key == "A":
            weekday = _WEEKDAYS.index(value.lower())
        elif key == "a":
            weekday = _WEEKDAYS_ABBREVIATED.index(value.lower())
        elif key == "w":
            day_of_week = int(value)
            weekday = 6 if day_of_week == 0 else day_of_week - 1
        elif key == "u":
            weekday = int(value) - 1
        elif key == "j":
            julian = int(value)
        elif key == "U" or key == "W":
            week_of_year = int(value)
            week_starts_monday = key == "W"
        elif key == "V":
            iso_week = int(value)
        elif key == "z" or key == "colon_z":
            if value == "Z":
                parsed.gmtoff = 0
            elif value:
                parsed.gmtoff, parsed.gmtoff_fraction = _offset(value, value)
        elif key == "Z":
            zone = value.lower()
            for index, names in enumerate(patterns.timezone):
                if zone in names:
                    # Two zones of one name with daylight saving cannot be told apart.
                    if (
                        patterns.tzname[0] == patterns.tzname[1]
                        and patterns.daylight != 0
                        and zone not in ("utc", "gmt")
                    ):
                        break
                    parsed.tz = index
                    break
    if iso_year is not None:
        if julian is not None:
            raise ValueError(
                "Day of the year directive '%j' is not compatible with ISO year directive "
                "'%G'. Use '%Y' instead."
            )
        if iso_week is None or weekday is None:
            raise ValueError(
                "ISO year directive '%G' must be used with the ISO week directive '%V' and "
                "a weekday directive ('%A', '%a', '%w', or '%u')."
            )
    elif iso_week is not None:
        if year is None or weekday is None:
            raise ValueError(
                "ISO week directive '%V' must be used with the ISO year directive '%G' and "
                "a weekday directive ('%A', '%a', '%w', or '%u')."
            )
        raise ValueError(
            "ISO week directive '%V' is incompatible with the year directive '%Y'. "
            "Use the ISO year '%G' instead."
        )
    leap_year_fix = False
    if year is None:
        if month == 2 and day == 29:
            # 1904 is the first leap year of the 20th century.
            year = 1904
            leap_year_fix = True
        else:
            year = 1900
    if julian is None and weekday is not None:
        if week_of_year is not None:
            julian = _julian_from_week(year, week_of_year, weekday, week_starts_monday)
        elif iso_year is not None and iso_week is not None:
            year, month, day = _from_isocalendar(iso_year, iso_week, weekday + 1)
        if julian is not None and julian <= 0:
            year -= 1
            julian += 366 if _is_leap(year) else 365
    if julian is None:
        julian = _ordinal(year, month, day) - _ordinal(year, 1, 1) + 1
    else:
        year, month, day = _from_ordinal(julian - 1 + _ordinal(year, 1, 1))
    if weekday is None:
        weekday = _weekday(year, month, day)
    parsed.tzname = groups.get("Z")
    if leap_year_fix:
        year = 1900
    parsed.year = year
    parsed.month = month
    parsed.day = day
    parsed.weekday = weekday
    parsed.julian = julian
    return parsed
