# typy-test: LIB-35
# typy-expect: accepted
from datetime import UTC, date, datetime, time, timedelta, timezone

when = datetime(2024, 3, 10, 14, 30, 45, 250000)
print(repr(when), when, when.isoformat(" "), when.isoformat(timespec="minutes"))
print(when.date(), when.time(), when.ctime(), when.timetuple().tm_yday, when.isocalendar())
print(when + timedelta(hours=10), when - datetime(2024, 1, 1), when.replace(microsecond=0))
print(datetime.combine(date(2024, 1, 2), time(3, 4)), datetime.fromordinal(5))
print(datetime.fromisoformat("2024-03-10 14:30"), datetime.fromisoformat("20240310T143045Z"))
print(repr(datetime.fromisoformat("2024-03-10T14:30:45.5-05:00")))
print(when.strftime("%Y-%m-%dT%H:%M:%S.%f %a %p"), f"{when:%x %X}", format(when, "%c"))
here = datetime(2024, 3, 10, 14, 30, tzinfo=UTC)
there = datetime(2024, 3, 10, 9, 30, tzinfo=timezone(timedelta(hours=-5)))
print(here == there, here - there, hash(here) == hash(there), here.timestamp(), there.astimezone(UTC))
print(datetime.fromtimestamp(1700000000.5, UTC), datetime.fromtimestamp(-1.25, UTC))
print(type(datetime.now(UTC)).__name__, datetime.now(UTC).tzinfo, isinstance(when, date))
try:
    print(when < here)
except TypeError as error:
    print("TypeError", error)
try:
    print(when - here)
except TypeError as error:
    print("TypeError", error)
print(when == here, when == date(2024, 3, 10))


class Stamp(datetime):
    def label(self) -> str:
        return f"at {self.hour}"


stamp = Stamp(2024, 1, 1, 5)
print(repr(stamp), stamp.label(), type(stamp + timedelta(days=1)).__name__, stamp - when)
