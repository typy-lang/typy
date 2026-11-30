# typy-test: LIB-35
# typy-expect: accepted
# The values of `datetime` and `fractions` give CPython's arithmetic, text, comparisons and
# errors at their limits.
from datetime import date, datetime, time, timedelta, timezone
from fractions import Fraction


def check_date_arithmetic() -> None:
    day = date(2024, 2, 28)
    print(day + timedelta(days=1), day + timedelta(days=2), date(2023, 12, 31) + timedelta(1), day - date(2024, 1, 1), day.weekday(), day.isoformat())
    print(day.replace(year=2023), date.fromisoformat("2024-03-01"), day.toordinal(), date.fromordinal(738945), day < date(2024, 3, 1), day.strftime("%Y/%m/%d %a %j"))


def check_timedelta_normalize() -> None:
    print(timedelta(days=-1, seconds=1), timedelta(hours=25), timedelta(microseconds=-1), timedelta(weeks=1) // timedelta(days=2), timedelta(minutes=90).total_seconds())
    print(repr(timedelta(seconds=-5)), abs(timedelta(days=-2)), timedelta(1) * 1.5, timedelta(3) / 2, -timedelta(hours=1))


def check_datetime_and_zones() -> None:
    moment = datetime(2024, 3, 10, 12, 30, 45, 123456)
    utc = moment.replace(tzinfo=timezone.utc)
    print(moment, moment.isoformat(), utc, utc.astimezone(timezone(timedelta(hours=5, minutes=30))), moment.date(), moment.time())
    print(datetime.fromisoformat("2024-01-02T03:04:05"), moment - datetime(2024, 1, 1), moment.timestamp() > 0, utc.utcoffset(), time(23, 59, 59))


def check_fraction_arithmetic() -> None:
    half = Fraction(1, 2)
    third = Fraction(1, 3)
    print(half + third, half - third, half * third, half / third, half**2, -half, abs(Fraction(-3, 4)), Fraction(6, -8))
    print(Fraction("3/7"), Fraction("1.25"), Fraction(0.5), Fraction(2.5).limit_denominator(10), half < third, half == 0.5, float(third), int(Fraction(7, 2)), round(Fraction(5, 2)))


def check_fraction_errors() -> None:
    try:
        Fraction(1, 0)
    except ZeroDivisionError as error:
        print("ZeroDivisionError", error)
    try:
        Fraction("x/2")
    except ValueError as error:
        print("ValueError", error)


check_date_arithmetic()
check_timedelta_normalize()
check_datetime_and_zones()
check_fraction_arithmetic()
check_fraction_errors()
