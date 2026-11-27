# typy-test: LIB-35
# typy-expect: accepted
from datetime import MAXYEAR, MINYEAR, date, timedelta

span = timedelta(days=1, hours=2, minutes=3, seconds=4.5, milliseconds=6)
print(repr(span), span, span.total_seconds(), -span, abs(-span), span * 0.5, span / 4)
print(span // timedelta(minutes=7), span % timedelta(hours=5), divmod(span, timedelta(days=1)))
print(timedelta(weeks=1.5, seconds=-1), timedelta.min, timedelta.max, timedelta.resolution)
leap = date(2024, 2, 29)
print(repr(leap), leap, leap.isoformat(), leap.ctime(), leap.weekday(), leap.isoweekday())
print(leap.toordinal(), date.fromordinal(738945), leap.isocalendar(), leap.isocalendar().week)
print(leap + timedelta(days=1), leap - timedelta(days=366), leap - date(2000, 1, 1))
print(leap.replace(year=2023, day=28), leap < date(2025, 1, 1), sorted([leap, date(1999, 1, 1)]))
print(date.fromisoformat("2021-03-04"), date.fromisoformat("2021W017"), date.fromisocalendar(2020, 53, 7))
print(leap.strftime("%Y-%m-%d %a %B %j %U %W %%"), f"{leap:%d/%m/%Y}", format(leap, ""))
print(date.min, date.max, MINYEAR, MAXYEAR, hash(leap) == hash(date(2024, 2, 29)))
for text in ["x", "2021-1-01", "2021-W54-1"]:
    try:
        date.fromisoformat(text)
    except ValueError as error:
        print("ValueError", error)
try:
    date.max + timedelta(days=1)
except OverflowError as error:
    print("OverflowError", error)


class Day(date):
    def label(self) -> str:
        return f"day {self.day}"


day = Day(2024, 1, 5)
print(repr(day), day.label(), day == date(2024, 1, 5), type(Day.fromordinal(5)).__name__)
