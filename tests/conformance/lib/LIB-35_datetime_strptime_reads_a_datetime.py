# typy-test: LIB-35
# typy-expect: accepted
# datetime.strptime reads a datetime by a format, with microseconds and a UTC offset, which
# gives a timezone named by %Z when the text has one.
from datetime import datetime

for text, form in [
    ("2026-11-27 14:05:06", "%Y-%m-%d %H:%M:%S"),
    ("2026-11-27T14:05:06.25", "%Y-%m-%dT%H:%M:%S.%f"),
    ("2026-11-27 14:05 +0530", "%Y-%m-%d %H:%M %z"),
    ("2026-11-27 14:05 -08:00", "%Y-%m-%d %H:%M %z"),
    ("2026-11-27 14:05 Z", "%Y-%m-%d %H:%M %z"),
    ("2026-11-27 14:05 +0100 UTC", "%Y-%m-%d %H:%M %z %Z"),
    ("27 Nov 2026", "%d %b %Y"),
    ("Friday 27 November 2026 2pm", "%A %d %B %Y %I%p"),
]:
    parsed = datetime.strptime(text, form)
    print(parsed, repr(parsed), parsed.tzinfo, parsed.utcoffset())
try:
    datetime.strptime("2026-11-27 14:05", "%Y-%m-%d")
except ValueError as error:
    print("ValueError", error)
