# typy-test: LIB-32
# typy-expect: rejected E0425 at 6:21
# `date.strptime` is Python 3.14's, so CPython 3.12 raises `AttributeError`.
import datetime

print(datetime.date.strptime("2026-11-28", "%Y-%m-%d"))
