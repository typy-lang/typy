# C interoperability

A TyPy program calls C libraries through the standard `ctypes` module, so
the same program runs under CPython, and `typy build --lib` builds a module
as a C library that C, C++, Rust and Python programs call as they call any
C library (FFI-01 to FFI-05, CLI-09).

## What TyPy accepts

| Item | Rule |
| --- | --- |
| `typy build --lib static FILE` writes `libNAME.a`, and `--lib shared` writes `libNAME.so` on Linux and `libNAME.dylib` on macOS, beside the file or at `-o PATH`, for the module `NAME` | CLI-09 |
| A library with a version is named as Linux names libraries, such as `libNAME.so.5.0` with links | CLI-13 |
| A library with a version for macOS is named as macOS names libraries, such as `libNAME.5.dylib` with the link `libNAME.dylib` | CLI-16 |
| The functions the module's `__all__` lists are exported under their own names, and the build writes the C header `NAME.h` beside the library | FFI-05 |
| The build also writes `NAME_binding.py`, a module that loads the library with `ctypes` and defines a typed function for each export, and its stub `NAME_binding.pyi` | FFI-08 |
| `int`, `float` and `bool` are `int64_t`, `double` and `bool` in C, and a result of `None` is `void` | FFI-05 |
| An exception never reaches C: a `SystemExit` ends the process with its status, and any other exception is printed and the process aborts | EXC-05 |
| `NAME = ctypes.CDLL("library")` or `ctypes.cdll.LoadLibrary("library")` at module level declares a library, which the build links | FFI-01 |
| `ctypes.CDLL(None)` declares the C library and the C maths library, which every program links, on every system | FFI-14 |
| A C function whose `argtypes` and `restype` are assigned at module level is called directly, with the conversions `ctypes` defines | FFI-02, FFI-03 |
| `ctypes` objects, pointers and arrays hold C memory as in CPython, and a C function writes them through `byref` and `POINTER` parameters | FFI-03 |
| `ctypes.Structure` subclasses with a literal `_fields_` list are laid out as C lays out a struct, and pass to C by pointer or by value | FFI-03 |
| `c_char`, `c_wchar` and `c_wchar_p`, `create_string_buffer`, `cast` and `addressof`, pointers to and arrays of pointers and arrays, arrays sized when the program runs, slices, `byref` as a value, assigning `contents`, and `ctypes` classes and functions as values | FFI-10 |
| `ctypes.Union` subclasses, bit fields, structures derived from structures, `_fields_` assigned after the class, `_pack_`, `_align_`, `_layout_` and `_anonymous_`, and the methods, properties and class variables of a structure class | FFI-11 |
| A library and the C functions it declares are values a program stores, passes, calls through and prints, and `ctypes.CDLL` annotates any library | FFI-09 |
| `ctypes.CFUNCTYPE` makes the class of pointers to C functions of a prototype, whose objects C calls back into a function of the program, and which the program calls | FFI-06 |
| `typy bind HEADER...` writes the `ctypes` declarations of the functions, types and constants of C headers as a module | FFI-07 |
| `typy.toml` says whether each library is linked statically or dynamically, and where the linker looks | FFI-04 |

## Building a library

A library is a module whose `__all__` lists the functions it exports.
Save this as `geometry.py`:

<!-- typy-expect: accepted -->
```python
__all__ = ["area", "is_square"]

calls = 0


def area(width: float, height: float) -> float:
    global calls
    calls += 1
    return width * height


def is_square(width: int, height: int) -> bool:
    return width == height
```

`typy build --lib static geometry.py` writes `libgeometry.a` and
`geometry.h`, which declares:

```text
double area(double width, double height);
bool is_square(int64_t width, int64_t height);
```

A C program includes the header and links the library and the C maths
library, which the runtime in the library calls:

```sh
cc -o shapes shapes.c -L. -lgeometry -lm -Wl,--gc-sections
```

`--gc-sections` leaves out the parts of the runtime that no export
reaches.

## Calling a library from Python

`typy build --lib shared geometry.py` writes `libgeometry.so`, and beside
it `geometry_binding.py`, a module that loads the library with `ctypes`
and defines a function of the same name and types for each export, and
its stub `geometry_binding.pyi`, which type checkers read. A Python
program imports the binding:

```text
>>> import geometry_binding as geometry
>>> geometry.area(2.0, 3.5)
7.0
>>> geometry.is_square(3, 3)
True
```

The binding loads the library by its soname, or on macOS its install
name, as a program loads any C library, so the dynamic loader finds it
where the library is installed, or in a directory `LD_LIBRARY_PATH`
names, `DYLD_LIBRARY_PATH` on macOS:

```sh
LD_LIBRARY_PATH=$PWD python3 shapes.py
```

A library built with `--lib static` gets the same binding, which loads
the shared library of the same release, since CPython loads only shared
libraries.

## Naming a library by its version

A library's files carry the release of its version: the module's
`__version__`, or else `version` in `typy.toml`, for a module that has
none. The release is the numbers the version starts with, so
`__version__ = "5.0rc1"` names the files after `5.0`:

| Kind | Library | Links | Soname |
| --- | --- | --- | --- |
| `--lib shared` | `libgeometry.so.5.0` | `libgeometry.so.5` and `libgeometry.so` | `libgeometry.so.5` |
| `--lib static` | `libgeometry.5.0.a` | `libgeometry.a` | none |

`-lgeometry` finds the library through its link, and a program linked
with a shared library loads it by its soname, so it keeps working when
release 5.1 replaces 5.0. Without a version, the files are
`libgeometry.so` and `libgeometry.a`. With `-o PATH`, the library is
written at that path alone. A `__version__` that does not start with a
number, or that differs from `version` in `typy.toml`, is E0429.

On macOS a shared library is named by its major version alone, which is
also its install name, and records the release as its versions; a static
library is `libgeometry.a` whatever its version (ADR-0056):

| Kind | Library | Link | Install name | Versions |
| --- | --- | --- | --- | --- |
| `--lib shared` | `libgeometry.5.dylib` | `libgeometry.dylib` | `libgeometry.5.dylib` | compatibility 5.0, current 5.0 |
| `--lib static` | `libgeometry.a` | none | none | none |

Release 5.1 rewrites `libgeometry.5.dylib` with the current version 5.1,
and a program linked with release 5.0 loads it.

## How a library runs

The module runs once, when the library is loaded: when the program starts,
for a library it links, or when `ctypes.CDLL` loads it. That is when CPython
runs a module's body, on import, so the module's variables hold their
values before the first call. The module's `__name__` is its own name, so
code under `if __name__ == "__main__":` does not run, and `sys.argv` is
`['']`. What the module and the exports print is written before each call
returns, so it keeps its order with what the program prints, as long as the
program writes its own output before it calls the library, as
`fflush(stdout)` or `python3 -u` does.

An export's name is its C symbol. Its parameters and result are `int`,
`float` and `bool`, and it may return `None`. A function that takes or
returns other values needs an export of these types that calls it. An
`int` result outside `int64_t` raises `OverflowError`, which ends the
process as any exception does. The runtime is not safe to call from two
threads at once, so a program calls a library's exports from one thread at
a time; each call may come from a different thread. A recursion too deep
for the calling thread's stack raises `RecursionError`, also on a thread the
program created with a stack smaller than the main thread's. Each library
holds its own copy of the runtime, so a program may link several TyPy
libraries.

An export may not take a name the runtime calls in the C library, such as
`read`, `free` or `sqrt`, or one C keeps for itself, such as `__init`; the
build reports E0429 and names the function. Building with `--lib` checks
the names: `typy check --lib static geometry.py` reports the same
diagnostics without writing a library.

## Calling C through ctypes

A program declares a library and each function it calls, as a program for
CPython does, and TyPy compiles each call into a direct call of the C
function, with the library linked when the program is built (ADR-0047):

<!-- typy-expect: accepted -->
```python
import ctypes

libm = ctypes.CDLL(None)
libm.cbrt.argtypes = [ctypes.c_double]
libm.cbrt.restype = ctypes.c_double


def side(volume: float) -> float:
    return libm.cbrt(volume)


print(side(27.0), side(1000.0))
```

A library is named by a string literal, the file name its system gives
it, such as `libm.so.6` on Linux or `libm.dylib` on macOS, or by `None`.
`ctypes.CDLL(None)` declares the C library and the C maths library, which
every program links, so a program that calls only their functions builds
and runs alike on Linux and macOS, as under CPython, where it calls the
functions the process has loaded (FFI-14). Both `argtypes` and `restype`
are assigned at module level, once, before the function is called at
module level; a declaration that breaks one of these is E0430.
An argument of a type the declaration does not take is E0404 when the
program is compiled. Each value converts as `ctypes` converts it:

| Type | Argument | Result |
| --- | --- | --- |
| `c_int8` to `c_uint64`, `c_byte`, `c_short`, `c_int`, `c_long`, `c_longlong` and their unsigned forms, `c_size_t`, `c_ssize_t` | An `int` or a `bool`, wrapped to the type's width | An `int` |
| `c_float`, `c_double` | An `int`, a `float` or a `bool` | A `float` |
| `c_bool` | Any value, by its truth | A `bool` |
| `c_char_p` | `bytes`, whose own buffer C reads, or `None` | `bytes`, or `None` for null |
| `c_void_p` | An `int`, `bytes` or `None` | An `int`, or `None` for null |
| `c_char` | `bytes` of one byte, or an `int` in `range(256)` | `bytes` of one byte |
| `c_wchar` | A `str` of one character | A `str` of one character |
| `c_wchar_p` | A `str`, whose characters C reads as `wchar_t`, an `int` address, or `None` | A `str`, or `None` for null |

An `int` too large for a `float`, `bytes` of another length than one for
a `c_char`, or an `int` outside `range(256)`, raises
`ctypes.ArgumentError`, as in CPython. A library or a function the linker
cannot find stops the build with E0702, where CPython raises `OSError` or
`AttributeError` when the program runs.

## Objects, pointers and arrays

A `ctypes` object holds a C value in memory a C function can write. A
parameter declared as `ctypes.POINTER(T)` takes the object's address,
whether the program passes `ctypes.byref(x)`, the object itself, an array
of `T`, a pointer from `ctypes.pointer(x)`, or `None` for null (ADR-0048):

<!-- typy-expect: accepted -->
```python
import ctypes

libm = ctypes.CDLL(None)
libm.frexp.argtypes = [ctypes.c_double, ctypes.POINTER(ctypes.c_int)]
libm.frexp.restype = ctypes.c_double

exponent = ctypes.c_int()
mantissa = libm.frexp(48.0, ctypes.byref(exponent))
print(mantissa, exponent.value, exponent)

Numbers = ctypes.c_int * 4
numbers = Numbers(1, 2, 3)
numbers[3] = numbers[0] + len(numbers)
print(list(numbers), sum(numbers), ctypes.sizeof(numbers))

pointer = ctypes.pointer(exponent)
pointer[0] += 1
print(exponent.value, pointer.contents)
```

| Operation | Gives |
| --- | --- |
| `T(value)`, `T()` | An object of a scalar type holding the value converted as an argument is, or zero, `None` or `False` |
| `x.value`, `x.value = v` | The value as a result of type `T` is, and a new value converted and wrapped to the type's width |
| `ctypes.pointer(x)`, `POINTER(T)(x)`, `POINTER(T)()` | A pointer that keeps `x` alive, or a null pointer, for any class `T`, a pointer or an array too |
| `p.contents`, `p[i]`, `p[i] = v` | The object pointed to, and the value of an item; a null pointer raises `ValueError` |
| `p.contents = x` | The pointer points at `x`, which it keeps alive |
| `T * n`, `(T * n)(items)` | An array class of `n` items of any class, and an array, the rest zero; a negative `n` raises `ValueError` |
| `a[i]`, `a[i] = v`, `len(a)`, `for v in a`, `v in a` | Items counted from the end when negative; one outside raises `IndexError` |
| `a[i:j:k]`, `p[i:j:k]` | A list of the items' values, `bytes` of `c_char` items or a `str` of `c_wchar` items; a pointer's slice needs its stop |
| `a.value`, `a.raw` | Of an array of `c_char`, its bytes up to the first zero one, and all of them; of an array of `c_wchar`, its text up to the first zero |
| `ctypes.sizeof(T)`, `ctypes.sizeof(x)` | The bytes of the class on 64-bit Linux |
| `ctypes.byref(x)`, `ctypes.byref(x, n)` | A `CArgObject` of the address of `x`, moved on `n` bytes, which a pointer parameter takes |
| `ctypes.addressof(x)` | The address of the object's memory, an `int` |
| `ctypes.cast(x, T)` | An object of the pointer class `T`, `c_void_p`, `c_char_p` or `c_wchar_p` holding the address `x` stands for, which keeps `x` alive |
| `ctypes.create_string_buffer(init, size)` | An array of `c_char` holding `init`, in `size` bytes or one more than `init` has; of an `int`, that many zero bytes |
| `repr(x)`, `bool(x)`, `x == y` | As in CPython: `c_long(7)` for a `c_int64`, the value's truth, and identity |

A `POINTER(T)` result is a new pointer over memory the C library owns.
A `ctypes` class is a value as in CPython: a name holds it, `type(x)`
gives it, `isinstance` tests it and an annotation names its objects, and
`sizeof`, `pointer`, `cast` and the other functions of `ctypes` are values
a call reaches through (FFI-10).

## Text buffers and addresses

A buffer whose size the program knows only when it runs is an array made
then, such as one `create_string_buffer` gives. A C function writes it
through a `c_char_p`, `c_void_p` or pointer parameter, which takes the
array's memory, and the program reads its `value` or a slice of it:

<!-- typy-expect: accepted -->
```python
import ctypes

libc = ctypes.CDLL(None)
libc.strncpy.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_size_t]
libc.strncpy.restype = ctypes.c_char_p

size = 16
buffer = ctypes.create_string_buffer(size)
libc.strncpy(buffer, b"typed python", size - 1)
print(buffer.value, buffer[0:5], len(buffer))

numbers = (ctypes.c_double * size)()
numbers[2] = 1.5
start = ctypes.cast(numbers, ctypes.POINTER(ctypes.c_double))
print(start[1:3], ctypes.addressof(numbers) == ctypes.addressof(start.contents))
```

An array class made while the program runs is the same class as one
written with a literal length, so `(c_int * n) is (c_int * 3)` when `n`
is 3, as in CPython. Writing an array into an item or a field whose class
was made while the program runs checks the length then, and raises
`TypeError` when they differ.

## Structures

A class whose one base is `ctypes.Structure`, with a `_fields_` list
written in the class, is a C struct: each field sits where a C compiler
puts it, and a C function takes the structure by pointer or by value
(ADR-0049):

<!-- typy-expect: accepted -->
```python
import ctypes

libc = ctypes.CDLL(None)


class Division(ctypes.Structure):
    _fields_ = [("quotient", ctypes.c_int), ("remainder", ctypes.c_int)]


class Segment(ctypes.Structure):
    _fields_ = [("start", Division), ("ends", ctypes.c_int * 2)]


libc.div.argtypes = [ctypes.c_int, ctypes.c_int]
libc.div.restype = Division

result = libc.div(17, 5)
print(result.quotient, result.remainder)
segment = Segment(result, ends=(ctypes.c_int * 2)(1, 2))
segment.start.quotient += 10
print(segment.start.quotient, list(segment.ends), ctypes.sizeof(Segment))
```

`S(...)` takes the fields in order, then by name; too many values, a name
that is not a field, or a field given twice is E0404. A scalar field reads
and assigns as `value` does. A field of `c_char` or `c_wchar` items reads
as its text up to the first zero, and takes `bytes` or a `str` that fits,
as in CPython. A structure, array or pointer field reads as
an object over the field's memory, so a change through it changes the
structure, and assigning one copies it. A structure passed to or returned
from a C function by value follows the target's C calling convention:
System V on x86_64 Linux, AAPCS64 on AArch64 Linux, and Apple's arm64
convention on macOS (FFI-12, FFI-13).

A structure's layout is fixed when the program is compiled, so the
length of an array in `_fields_` is an integer literal, or a name
declared `Final` at module level before the class, or `+`, `-`, `*` and
`//` of those; any other length is E0430 (FFI-10, ADR-0162):

<!-- typy-expect: accepted -->
```python
import ctypes
from typing import Final

NAME_SIZE: Final = 8


class Entry(ctypes.Structure):
    _fields_ = [("name", ctypes.c_char * NAME_SIZE),
                ("scores", ctypes.c_int * (NAME_SIZE // 2))]


entry = Entry(b"ada", (ctypes.c_int * 4)(3, 1, 4, 1))
print(entry.name, list(entry.scores), ctypes.sizeof(Entry))
```

## Unions, bit fields and derived structures

A `ctypes.Union` subclass places every field at its start. A field given
a width, `("name", type, bits)`, is a bit field of an integer or `c_bool`
type: it reads its bits, by their sign for a signed type, and takes an
`int` wrapped to its width, or the truth of a value for `c_bool`. A class
derived from a structure places its own fields after its base's, and an
object of it stands wherever its base's does, as a field's value, a C
function's argument or a pointer's target:

<!-- typy-python: 3.14 -->
<!-- typy-expect: accepted -->
```python
import ctypes


class Word(ctypes.Union):
    _fields_ = [("whole", ctypes.c_uint32), ("bytes", ctypes.c_uint8 * 4)]


class Header(ctypes.Structure):
    _fields_ = [("version", ctypes.c_uint8, 4), ("flags", ctypes.c_uint8, 4)]


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]


class Point3(Point):
    _fields_ = [("z", ctypes.c_int)]


word = Word(0x01020304)
header = Header(version=6, flags=17)
print(list(word.bytes), header.version, header.flags, ctypes.sizeof(Header))
print(Point3(1, 2, 3).z, isinstance(Point3(), Point), ctypes.sizeof(Point3))
```

Bit fields are laid out as GCC lays them out on Linux and macOS, as
CPython 3.14 and later lay them out. `_layout_ = "ms"` asks for the layout
of Microsoft's compiler, `_pack_` caps the alignment of each field under
that layout, and `_align_` raises the alignment of the whole. `_pack_`
without `_layout_` gives Microsoft's layout and warns, as CPython 3.14
does, with a `DeprecationWarning`. `_anonymous_` names fields whose own
fields read and write through the outer structure.

A class with no `_fields_` in its body takes them from one assignment at
module level after it, so a structure holds a pointer to its own class:

<!-- typy-expect: accepted -->
```python
import ctypes


class Node(ctypes.Structure):
    pass


Node._fields_ = [("value", ctypes.c_int), ("next", ctypes.POINTER(Node))]
last = Node(2, None)
first = Node(1, ctypes.pointer(last))
print(first.next.contents.value, bool(last.next))
```

## Methods and class variables of a structure

A structure class may define methods, properties with setters, static
and class methods, class variables, `__init__`, `__repr__` and `__str__`.
A method reads and writes the object's fields through `self`, and in a
method `super().__init__(...)` gives the fields their values as
`Structure.__init__` does (ADR-0163):

<!-- typy-expect: accepted -->
```python
import ctypes


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]
    UNIT = 10

    def __init__(self, x: int, y: int = 0) -> None:
        super().__init__(x * Point.UNIT, y * Point.UNIT)

    def __repr__(self) -> str:
        return f"Point({self.x}, {self.y})"

    @property
    def total(self) -> int:
        return self.x + self.y

    @classmethod
    def origin(cls) -> "Point":
        return cls(0)


point = Point(1, 2)
print(point, point.total, Point.origin(), [point])
```

A class method called through a derived class, or an object of one, takes
that class. A special method other than `__init__`, `__repr__` and
`__str__`, a member that a derived class defines again, and a method held
as a value are planned for 1.0 (FFI-16). An attribute assigned to an
object that is no field, which CPython adds to the object, is planned for
2.0 with attributes added to any object (CLS-62).

## Libraries and C functions as values

A library is a value: you can store it in a variable, a list or an
attribute, pass it to a function, compare it with `is` and print it. A
parameter annotated `ctypes.CDLL` takes any library, and a C function its
declarations declare is a value too, which you can pass where a
`Callable` is expected (FFI-09, ADR-0164):

<!-- typy-expect: accepted -->
```python
import ctypes
from typing import Callable

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int


def distance(library: ctypes.CDLL, a: int, b: int) -> int:
    return library.abs(a - b)


def apply(function: Callable[[int], int], values: list[int]) -> list[int]:
    return [function(value) for value in values]


absolute = libc.abs
print(distance(libc, 3, 10), apply(absolute, [-1, 2, -3]))
print(sorted([-5, 2, -1], key=libc.abs), absolute is libc.abs)
print(libc._name, type(libc).__name__, type(absolute).__name__)
```

A library is written as CPython writes it, `<CDLL 'None', handle ... at
0x...>`; TyPy links the library when it builds the program, so the handle
it writes is the address of the library's object. A C function is written
`<_FuncPtr object at 0x...>`.

Each call through a value is checked when the program is compiled. A value
of one library calls the functions that library declares. A value of
`ctypes.CDLL` may hold any library. It calls a function only when every
library the program declares gives that function the same `argtypes` and
`restype`; otherwise the call is E0430.

A C function read without a `Callable` type takes the one type each
`argtypes` entry takes:

| `argtypes` entry | Parameter |
| --- | --- |
| An integer type | `int` |
| `c_float`, `c_double` | `float` |
| `c_char_p` | `bytes \| None` |
| `c_wchar_p` | `str \| None` |
| `c_char` | `bytes` |
| `c_wchar` | `str` |
| A structure | The structure's objects |

A parameter of `c_bool`, `c_void_p`, a pointer or an array takes values of
several types. Such a function needs the `Callable` type of the variable,
or of the parameter it is passed to, and without one it is E0203:

<!-- typy-expect: accepted -->
```python
import ctypes
from typing import Callable

libc = ctypes.CDLL(None)
libc.memset.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_size_t]
libc.memset.restype = ctypes.c_void_p

buffer = ctypes.create_string_buffer(b"abc")
fill: Callable[[int, int, int], int | None] = libc.memset
fill(ctypes.addressof(buffer), ord("z"), 2)
print(buffer.value)
```

`copy.copy` of a library gives a new object of the same library, and
`copy.copy` and `copy.deepcopy` of a C function raise `ValueError`, as in
CPython.

## Callbacks

A C function such as `qsort` takes a pointer to a function it calls back.
`ctypes.CFUNCTYPE(restype, *argtypes)` makes the class of such pointers.
Calling the class with a function of the program makes a callback. When
TyPy builds the program, it writes a C function that converts each value
C passes, calls your function and converts its result back (FFI-06,
ADR-0165):

<!-- typy-expect: accepted -->
```python
import ctypes

libc = ctypes.CDLL(None)
IntPointer = ctypes.POINTER(ctypes.c_int)
Compare = ctypes.CFUNCTYPE(ctypes.c_int, IntPointer, IntPointer)
libc.qsort.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, Compare]
libc.qsort.restype = None


def ascending(a: IntPointer, b: IntPointer) -> int:
    return a[0] - b[0]


values = (ctypes.c_int * 4)(3, -1, 2, 0)
libc.qsort(values, 4, ctypes.sizeof(ctypes.c_int), Compare(ascending))
print(list(values))
libc.qsort(values, 4, 4, Compare(lambda a, b: b[0] - a[0]))
print(list(values))
```

A callback takes the values C passes as a C function's results are
converted, and its result is converted as an argument is. A name bound to
a `CFUNCTYPE` class, or to a `POINTER` class, annotates a parameter, as
`IntPointer` does here. A function pointer object is also a value the
program calls, keeps in a structure's field and passes to a function:

<!-- typy-expect: accepted -->
```python
import ctypes

Unary = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int)


class Table(ctypes.Structure):
    _fields_ = [("apply", Unary)]


def double(value: int) -> int:
    return value * 2


table = Table()
table.apply = Unary(double)
print(table.apply(21), Unary(abs)(-4))
```

A callback is made of a function, a class or a built-in the module binds.
It may also be made of a function of a module, a static method, a C
function, or a `lambda` that reads no variable of the function around it.
The callback's C function is part of the program, so it lives as long as
the program, and you need not keep a reference to it as CPython asks. An
exception the function raises is written to standard error as CPython
writes it, and C gets zero, where CPython leaves the result unset. A call
through a null function pointer, such as `Unary()`, raises
`ValueError: NULL pointer access`, where CPython ends the process.

## Converting a C header

`typy bind` reads the C headers of a library and writes a Python module of
their `ctypes` declarations (FFI-07, ADR-0166). It runs the C preprocessor
`cc -E` over the headers, so their macros and their own `#include` lines
expand as the library's build expands them. Then it reads the declarations
each header holds. Given this header, `shapes.h`:

```c
#include <stddef.h>

#define SHAPES_LIMIT (1 << 10)

typedef enum { CIRCLE, SQUARE } kind_t;

struct point {
    double x, y;
};

typedef struct node {
    int value;
    struct node *next;
} node_t;

int area(const struct point *points, size_t count);
void reset(node_t *node);
int describe(const char *format, ...);
```

the command writes the module `shapes.py` that loads `libshapes.so.1`:

```sh
typy bind shapes.h --library libshapes.so.1 -o shapes.py
```

```text
warning[W0701]: the function `describe` takes a variable number of arguments, so the module leaves it out
  --> shapes.h:18:1
```

After its docstring, the module holds the constants, a class for each
structure and union, an alias for each typedef, and the `argtypes` and
`restype` of each function:

```text
import ctypes

CIRCLE = 0
SQUARE = 1
SHAPES_LIMIT = 1024

library = ctypes.CDLL("libshapes.so.1")


class point(ctypes.Structure):
    _fields_ = [
        ("x", ctypes.c_double),
        ("y", ctypes.c_double),
    ]


class node(ctypes.Structure):
    pass


node._fields_ = [
    ("value", ctypes.c_int),
    ("next", ctypes.POINTER(node)),
]


kind_t = ctypes.c_int
node_t = node

library.area.argtypes = [ctypes.POINTER(point), ctypes.c_size_t]
library.area.restype = ctypes.c_int
library.reset.argtypes = [ctypes.POINTER(node)]
library.reset.restype = None
```

A program imports the module and calls the library through
`shapes.library`, and runs the same under CPython and TyPy. The command
takes these options:

| Option | Meaning |
| --- | --- |
| `--library NAME` | The library the module loads, as `ctypes.CDLL` names it; the C library and the C maths library when absent |
| `-o PATH` | Where to write the module; standard output when absent |
| `-I DIR` | A directory the preprocessor looks in for the headers the headers include |
| `--define NAME[=VALUE]` | A macro the preprocessor defines before it reads the headers |
| `-W`, `-A`, `-D W0701` | Report the declarations left out as warnings, not at all, or as errors, which write no module |

The module holds the declarations of each header named on the command
line, and the structures they reach in other headers. A library whose
declarations are spread over several headers is bound with all of them,
such as `typy bind zlib.h zconf.h`.

A declaration with no `ctypes` form is left out with W0701, which names
the reason:

- a function of a variable number of arguments;
- a variable;
- `long double`, or a union passed by value;
- a macro that takes parameters or stands for no constant;
- a name that is a Python keyword.

The module declares every function the headers declare. A function the
library does not export stops CPython with `AttributeError` when it
imports the module, and the TyPy build with E0702.

## Linking a library

A library is linked dynamically unless `typy.toml` says otherwise, and the
system loads it when the program starts. A project that ships its own
libraries names where the linker looks, and which to link into the
program:

```toml
library-paths = ["lib"]

[libraries."libtools.so.2"]
link = "static"
```

A static library is the archive named like the shared one up to `.so`, so
`libtools.so.2` links `lib/libtools.a`; on macOS, `libtools.2.dylib` links
the `libtools.a` of the first library path that holds it. A TyPy library's binding,
`tools_binding.py`, loads the library by its soname, so a TyPy program that
imports the binding calls the library directly, linked as `typy.toml`
says, and CPython runs the same program through `ctypes`.

## Differences from CPython

CPython names an array class after the module whose code made it first.
TyPy makes a class written with a literal length when it compiles the
program, and names it after `__main__`. A program that both calls
`create_string_buffer(3)` and writes `ctypes.c_char * 3` has one class,
which TyPy names `__main__.c_char_Array_3`, where CPython, having run
`create_string_buffer` first, names it `ctypes.c_char_Array_3`
(ADR-0162).

A C function held as a value hashes as any function does, where CPython
raises `TypeError`, and its class is written `<class 'ctypes._FuncPtr'>`,
where CPython writes `<class 'ctypes.CDLL.__init__.<locals>._FuncPtr'>`.
`copy.deepcopy` of a library raises `ValueError`, as CPython does once a
function of the library has been read, also when none was (ADR-0164).

## Planned

These forms are planned for 1.0 (FFI-16): a C function read through a
`ctypes.CDLL` value, a call through one that two libraries declare
differently, and `argtypes`, `restype`, `errcheck` and `_handle` read as
values. So are a callback of a function that captures variables, a bound
method or a function value, which needs a C function made while the
program runs, a callback that takes a structure or returns a structure,
a pointer, a string or a character, and the `use_errno` and
`use_last_error` keywords of `CFUNCTYPE`:

<!-- typy-expect: rejected E0201 at 6:16 -->
```python
import ctypes

libc = ctypes.CDLL(None)
libc.abs.argtypes = [ctypes.c_int]
libc.abs.restype = ctypes.c_int
print(libc.abs.restype)
```

The other names of `ctypes`, such as `memmove`, `memset`, `string_at`,
`create_unicode_buffer`, `get_errno` and `c_longdouble`, the module
`ctypes.util`, assigning a slice of an array, the field descriptors of a
structure class such as `Point.y.offset`, and the members of a structure
class the section above names are planned for 1.0 (FFI-16). `pydll`,
`PyDLL`, `pythonapi`, `py_object` and `PYFUNCTYPE` reach CPython's own C
API, which a TyPy program does not have, so they are E0202.
