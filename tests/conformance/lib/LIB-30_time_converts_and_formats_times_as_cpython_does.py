# typy-test: LIB-30
# typy-expect: accepted
# `time` gives the clocks, `sleep`, the broken-down time of `gmtime` and `localtime` as a
# `struct_time`, `mktime`, `strftime`, `asctime` and `ctime`, and CPython's errors for a
# field out of range or a negative sleep.
import time

epoch = time.gmtime(0)
print(epoch)
print(epoch.tm_year, epoch.tm_mon, epoch.tm_wday, epoch.tm_yday, epoch.tm_gmtoff)
moment = time.gmtime(1_700_000_000.75)
print(moment, len(moment), moment[0], moment[-1], list(moment)[:3])
print(time.strftime("%Y-%m-%d %H:%M:%S %a %b %j", moment))
print(time.asctime(moment), time.asctime(epoch))
leap = (2024, 2, 29, 12, 30, 45, 3, 60, 0)
print(time.strftime("%A %d %B %Y, %I:%M %p, day %j", leap), time.asctime(leap))
made = time.struct_time((2024, 1, 2, 3, 4, 5, 1, 2, 0))
print(made, made == (2024, 1, 2, 3, 4, 5, 1, 2, 0), made.tm_zone, made.tm_gmtoff)
print(hash(made) == hash((2024, 1, 2, 3, 4, 5, 1, 2, 0)), made == time.gmtime(0))
now = time.time()
print(now > 1.7e9, time.time_ns() > 1_700_000_000 * 10**9)
seconds = 1_700_000_000
print(time.mktime(time.localtime(seconds)) == seconds, time.ctime(seconds) == time.asctime(time.localtime(seconds)))
start = time.monotonic()
start_ns = time.perf_counter_ns()
time.sleep(0.01)
print(time.monotonic() - start >= 0.01, time.perf_counter_ns() > start_ns)
print(time.process_time() >= 0.0, time.thread_time_ns() >= 0, time.monotonic_ns() > 0)
print(isinstance(time.timezone, int), isinstance(time.altzone, int), time.daylight in (0, 1))
print(len(time.tzname), time.localtime().tm_year >= 2024)
try:
    time.sleep(-1)
except ValueError as error:
    print("ValueError", error)
try:
    time.strftime("%Y", (2024, 13, 1, 0, 0, 0, 0, 1, 0))
except ValueError as error:
    print("ValueError", error)
try:
    time.asctime((2024, 1, 1, 24, 0, 0, 0, 1, 0))
except ValueError as error:
    print("ValueError", error)
short: tuple[int, ...] = (1, 2)
for fields in [short, tuple(range(12))]:
    try:
        time.struct_time(fields)
    except TypeError as error:
        print("TypeError", error)
