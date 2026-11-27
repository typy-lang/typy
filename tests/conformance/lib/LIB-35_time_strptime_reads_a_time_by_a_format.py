# typy-test: LIB-35
# typy-expect: accepted
# time.strptime reads the fields a format names, fills the others as CPython does, and raises
# ValueError for text that does not match or a format with a bad directive.
import time

for text, form in [
    ("2026-11-27 14:05:06", "%Y-%m-%d %H:%M:%S"),
    ("Fri Nov 27 14:05:06 2026", "%a %b %d %H:%M:%S %Y"),
    ("friday, november 27 2026", "%A, %B %d %Y"),
    ("11/27/26", "%x"),
    ("02:05:06 PM", "%I:%M:%S %p"),
    ("12:30 am 2026 300", "%I:%M %p %Y %j"),
    ("2026 48 5", "%Y %W %w"),
    ("2026 0 3", "%Y %U %w"),
    ("2026-W48-5", "%G-W%V-%u"),
    ("69 1", "%y %m"),
    ("2026-11-27 UTC", "%Y-%m-%d %Z"),
]:
    parsed = time.strptime(text, form)
    print(tuple(parsed), parsed.tm_zone, parsed.tm_gmtoff)
print(time.strptime("Fri Nov 27 14:05:06 2026"))
for text, form in [
    ("2026-11-27 extra", "%Y-%m-%d"),
    ("nope", "%Y"),
    ("2026", "%Q"),
    ("2026-13-01", "%Y-%m-%d"),
    ("2026 001", "%G %j"),
    ("2026 48 1", "%Y %V %u"),
]:
    try:
        time.strptime(text, form)
    except ValueError as error:
        print("ValueError", error)
