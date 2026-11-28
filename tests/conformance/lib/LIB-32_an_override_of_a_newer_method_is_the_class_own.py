# typy-test: LIB-32
# typy-expect: accepted
# A class derived from one of the standard library may define a method a later Python adds
# to its base, which is the class's own under any floor; `datetime.strptime` is one.
import datetime


class Day(datetime.date):
    @classmethod
    def strptime(cls, date_string: str, format: str, /) -> "Day":
        return cls(2000, 1, int(date_string))


print(Day.strptime("5", "%d"), datetime.datetime.strptime("2026", "%Y"))
