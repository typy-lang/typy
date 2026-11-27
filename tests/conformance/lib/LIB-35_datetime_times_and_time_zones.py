# typy-test: LIB-35
# typy-expect: accepted
from datetime import UTC, datetime, time, timedelta, timezone, tzinfo

moment = time(13, 5, 7, 123456)
print(repr(moment), moment, moment.isoformat("minutes"), moment.isoformat("milliseconds"))
print(time.fromisoformat("10:11:12.5"), time.fromisoformat("T101112+05:30"), time(1, fold=1).fold)
print(moment.strftime("%H:%M:%S.%f %p %I"), moment.replace(hour=1), time.min, time.max)
india = timezone(timedelta(hours=5, minutes=30), "IST")
west = timezone(timedelta(hours=-3, minutes=-30))
print(repr(UTC), repr(india), repr(west), str(west), UTC is timezone.utc)
print(timezone.min, timezone.max, india.utcoffset(None), west.tzname(None), west.dst(None))
noon = time(12, 0, tzinfo=india)
print(noon, noon.utcoffset(), noon.tzname(), noon == time(6, 30, tzinfo=UTC), noon.strftime("%z %Z"))


class Fixed(tzinfo):
    def __init__(self, minutes: int, name: str) -> None:
        self.offset = timedelta(minutes=minutes)
        self.name = name

    def utcoffset(self, dt: datetime | None) -> timedelta:
        return self.offset

    def tzname(self, dt: datetime | None) -> str:
        return self.name

    def dst(self, dt: datetime | None) -> timedelta:
        return timedelta(0)


start = datetime(2024, 1, 1, tzinfo=Fixed(90, "PLUS"))
print(start, start.utcoffset(), start.tzname(), start.astimezone(UTC), start.timestamp())
print(start.astimezone(india), start == datetime(2023, 12, 31, 22, 30, tzinfo=UTC))
