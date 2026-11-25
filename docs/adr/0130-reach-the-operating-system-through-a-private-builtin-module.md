# ADR-0130: Reach the operating system through a private built-in module

## Status

Accepted

## Date

2026-11-25

## Context

`statistics`, `time` and `random` are written in typed Python that CPython
also runs, as ADR-0007 decides for the standard library (LIB-30). Python
alone cannot read a clock, sleep, break a time down in the local zone, format
it with the C library's `strftime`, or draw random bytes from the system, and
CPython's `random` seeds from the SHA-512 digest of a `str` or `bytes` seed,
which Python code would compute slowly. The modules need a small set of
functions of the system, reachable from Python, that a program cannot reach.

The project settled four questions on 2026-11-25: `random` gives CPython's
numbers for a seed, through a port of CPython's Mersenne Twister, its seeding
and its distributions; a `str`, `bytes` or `float` seed is digested with
SHA-512 in the runtime; a `statistics` result is `int | float`, as CPython
gives it; and `time.strptime` comes with `re` (LIB-35).

## Options considered

1. **A private module the checker gives.** `_typy` is a built-in module, as
   `math` is: the checker lists each function with the types of its
   parameters and its result, a call is checked as any call of a typed
   function, and the lowering calls one runtime function for each. Only a
   module of the standard library imports it.
2. **`ctypes` calls into the C library.** The modules would declare
   `clock_gettime`, `localtime_r` and the rest with `ctypes`. The layout of
   `struct tm` and `struct timespec`, and the clock IDs, differ between Linux
   and macOS, so the Python code would carry a branch per system, and each
   call would pass through the checks `ctypes` makes.
3. **Each module given by the compiler.** The checker and the runtime would
   give `time` and `random` as they give `math`. Each function and class
   would be Rust code with a signature table, where Python code is shorter
   and is compared with typeshed's stubs by the test of ADR-0097.

## Decision

Option 1. `_typy` gives eleven functions:

| Function | What it gives |
| --- | --- |
| `clock(which)`, `clock_ns(which)` | The wall clock (0), the monotonic clock (1), the process's CPU time (2) or the thread's (3), in seconds or nanoseconds |
| `sleep(seconds)` | Waits, again after a signal wakes it early |
| `broken_down(seconds, local)` | The ten fields of a time, in local time or in UTC |
| `zone_of(seconds, local)` | The name of the zone at that time |
| `mktime(fields)` | The seconds of a local time |
| `strftime(format, fields, zone, offset)` | The C library's text of a time |
| `zone_info()`, `zone_names()` | `timezone`, `altzone` and `daylight`, and `tzname`, as CPython computes them at start |
| `urandom(count)` | Random bytes of the system |
| `sha512(data)` | The SHA-512 digest of the data |

Each takes and gives `int`, `float`, `bool`, `str`, `bytes` or a list of
them, so the runtime functions need no layout of the program's types. The
runtime raises CPython's exceptions, such as `ValueError: sleep length must
be non-negative` and `OverflowError: mktime argument out of range`. The
loader reads `_typy` as a standard library module and gives E0206 to a
program module that imports it, as for any module TyPy does not give.

## Consequences

- `time`, `random` and `statistics` are Python modules compared with
  typeshed's stubs; the names `time` leaves out are listed with their reasons
  in `signature-differences.toml`.
- A seed gives CPython's numbers on every system, since the generator and its
  seeding run in Python and SHA-512 in the runtime, not in a system library.
- The clock IDs of CPython's `clock_gettime` are not given: they differ from
  one system to another, and the four clocks of `clock` are those every
  system TyPy targets has.
- A later module that needs the system, such as `os.path` (LIB-35), adds its
  functions to `_typy` in the same way.

## Related requirements

LIB-30, LIB-08, ADR-0007, ADR-0097, ADR-0119, ADR-0121.
