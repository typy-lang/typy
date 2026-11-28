# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.14
# `date.strptime` and `time.strptime` are Python 3.14's: each reads its fields from the text
# by the format, and `datetime.strptime` reads a `datetime` as before.
import datetime

print(datetime.date.strptime("2026-11-28", "%Y-%m-%d"))
print(repr(datetime.time.strptime("10:20", "%H:%M")))
print(repr(datetime.time.strptime("10:20:30.5 +0130", "%H:%M:%S.%f %z")))
print(datetime.datetime.strptime("2026-11-28 10:20", "%Y-%m-%d %H:%M"))
try:
    datetime.date.strptime("2026", "%H")
except ValueError as error:
    print("ValueError", error)
