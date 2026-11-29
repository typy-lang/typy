# Library reference

TyPy provides Python's built-in types, functions and exceptions, and the
modules of the standard library listed below, each with CPython's names,
results and errors. It adds no module of its own. Where a function behaves
as CPython's does, the
[Python Standard Library](https://docs.python.org/3/library/index.html)
documents it.

| Page | Area | Rules |
| --- | --- | --- |
| [Built-in types](built-in-types.md) | `int`, `float`, `str`, `bytes`, lists, tuples, dicts and sets | DAT |
| [Exceptions](exceptions.md) | Raising, catching and `with`, and the built-in exception classes | EXC |
| [Built-in functions and modules](functions-and-modules.md) | Builtins, methods of the built-in types, `%` formatting, `math`, `sys` and files | LIB |

TyPy 0.12 provides these modules of the standard library:

| Module | What TyPy provides | Described in |
| --- | --- | --- |
| `math` | Its constants and its functions of numbers | [Built-in functions and modules](functions-and-modules.md#the-math-module) |
| `sys` | `argv`, `exit`, the standard streams, the version and the recursion limit | [Built-in functions and modules](functions-and-modules.md#the-sys-module) |
| `dataclasses` | `dataclass` and `field` | [Classes](../reference/classes.md#dataclasses) |
| `abc` | `ABC` and `abstractmethod` | [Classes](../reference/classes.md#abstract-classes) |
| `enum` | `Enum`, `IntEnum`, `StrEnum`, `Flag`, `IntFlag` and `auto` | [Classes](../reference/classes.md#enum-classes) |
| `bisect` | `bisect`, `bisect_left`, `bisect_right`, `insort`, `insort_left` and `insort_right` | [Built-in functions and modules](functions-and-modules.md#the-bisect-module) |
| `heapq` | The heap functions, `merge`, `nlargest` and `nsmallest` | [Built-in functions and modules](functions-and-modules.md#the-heapq-module) |
| `itertools` | `count`, `cycle`, `repeat`, the iterators that end with their shortest input, `groupby` and the combinatoric iterators | [Built-in functions and modules](functions-and-modules.md#the-itertools-module) |
| `collections` | `deque`, `defaultdict`, `Counter` and `OrderedDict` | [Built-in functions and modules](functions-and-modules.md#the-collections-module) |
| `fractions` | `Fraction`, rational numbers of any size | [Built-in functions and modules](functions-and-modules.md#the-fractions-module) |
| `datetime` | `date`, `time`, `datetime`, `timedelta`, `tzinfo` and `timezone` | [Built-in functions and modules](functions-and-modules.md#the-datetime-module) |
| `os` and `os.path` | `os.path`, `os.fspath`, `os.PathLike` and the separators, and the functions of POSIX paths | [Built-in functions and modules](functions-and-modules.md#the-os-and-ospath-modules) |
| `pathlib` | `PurePath`, `Path` and their POSIX classes | [Built-in functions and modules](functions-and-modules.md#the-pathlib-module) |
| `copy` | `copy`, `deepcopy` and `Error`: shallow and deep copies of a value of any type | [Built-in functions and modules](functions-and-modules.md#the-copy-module) |
| `re` | Regular expressions: `Pattern`, `Match`, the flags, and the functions that search, split and replace | [Built-in functions and modules](functions-and-modules.md#the-re-module) |
| `string` | Its constants, `capwords` and `Template` | [Built-in functions and modules](functions-and-modules.md#the-string-module) |
| `base64` | The Base64, Base32, Base16, Ascii85 and Base85 encoders and decoders | [Built-in functions and modules](functions-and-modules.md#the-base64-module) |
| `textwrap` | `TextWrapper`, `wrap`, `fill`, `shorten`, `dedent` and `indent` | [Built-in functions and modules](functions-and-modules.md#the-textwrap-module) |
| `binascii` | `a2b_base64`, `b2a_base64`, `hexlify`, `unhexlify`, `crc32`, the uuencode and quoted-printable codecs, `crc_hqx`, their aliases and `Error` | [Built-in functions and modules](functions-and-modules.md#the-binascii-module) |
| `time` | The clocks, `sleep`, `struct_time`, `gmtime`, `localtime`, `mktime`, `strftime`, `asctime` and `ctime` | [Built-in functions and modules](functions-and-modules.md#the-time-module) |
| `random` | CPython's generator and distributions, `Random` and `SystemRandom` | [Built-in functions and modules](functions-and-modules.md#the-random-module) |
| `statistics` | Averages, middle values, spread, `linear_regression` and `NormalDist` | [Built-in functions and modules](functions-and-modules.md#the-statistics-module) |
| `typing`, `collections.abc` and `types` | Names for annotations, such as `Iterator`, `Final` and `Protocol` | [Modules](../reference/modules.md) |
| `ctypes` | Calls into C libraries, with C objects, pointers, arrays and structures | [C interoperability](../extending/c-interop.md) |

A module or name planned for a later release is refused with E0201,
naming the release: `json`, `functools`, `argparse`, `logging` and `csv`
(LIB-36) in 0.14; the rest of `os` (LIB-07), `unittest` (LIB-49),
`weakref` (MEM-07) and `cmath` (LEX-13) in 1.0; `threading`, `queue`,
`concurrent.futures` (LIB-46) and `asyncio` (FUN-21) in 1.1; and
`doctest` (LIB-48) in 2.0. Each other module is E0206, whose help lists
every module TyPy provides. From the Python floor 3.15, `math` also gives
`math.integer` (LIB-26).

Each module gives the results and messages of CPython 3.15, whatever the
Python floor (ADR-0029). A function, a class, a method or a parameter
that Python 3.13 or 3.14 adds, such as `heapq.heapify_max` of Python
3.14, is there from the floor that adds it. Under an earlier floor, a
program that uses it is refused with E0425, which names the floor, since
CPython of that version has no such name (LIB-32).
