# ADR-0164: Make a loaded library an immortal object and a C function a hidden function

## Status

Accepted

## Date

2026-11-29

## Context

A module declares a C library with `ctypes.CDLL` and each function's
`argtypes` and `restype` at module level, and the compiler turns each call
into a direct call linked when the program is built (ADR-0047). Until 0.13 a
library held no value when the program ran: a program could call its
functions through the variable the declaration binds, and nothing else.

FFI-09 makes a library and its functions values. A program stores a library
in a variable, an attribute or a list, passes it to a function annotated
`ctypes.CDLL`, and prints it. It reads `libc.abs` without calling it, to
store the function, pass it where a `Callable` is expected, and call it
later.

In CPython a library is a `CDLL` object that `repr` writes as
`<CDLL 'name', handle 7f... at 0x...>`. Reading a function gives a
`_FuncPtr` object, cached in the library, so `libc.abs is libc.abs` holds;
`repr` writes it as `<_FuncPtr object at 0x...>` and its `__name__` is the C
name. The `argtypes` and `restype` belong to that object, so each library
object has its own declarations.

## Options considered

1. **A library object that holds a table of its functions, read when the
   program runs.** A call through any library value would look the function
   up by name and convert its arguments by the declared types, as CPython
   does. Every call would pay for the lookup, and the checker could no
   longer give a call's result its type.
2. **An immortal object per declared library, and calls still resolved when
   the program is checked.** A value whose type is one library calls that
   library's declarations. A value of `ctypes.CDLL`, any library, calls a
   function that every library of the program declares alike. A function
   read as a value is a hidden function of the program that makes the call.
3. **As option 2, with a call through `ctypes.CDLL` dispatched on the
   library's identity when the program runs.** A library that does not
   declare the function would raise where CPython calls it with the
   conversions it guesses.

## Decision

Option 2.

- `Type::ForeignLibrary` holds the index of one library, or none for
  `ctypes.CDLL`, which holds any. Two libraries join as `ctypes.CDLL`.
- Each declared library is one immortal object of type `CDLL`, which holds
  the name the declaration gives, or none for `CDLL(None)`. `repr` and `str`
  write it as CPython does; the handle it writes is the object's address, as
  the library is linked when the program is built and has no handle of its
  own. `_name` reads the name.
- A call through a value of one library is checked against that library's
  declarations, and the value is evaluated first. A call through
  `ctypes.CDLL` is accepted when every library the program declares declares
  the function with the same `argtypes` and `restype`, so the call is the
  same whichever library the value holds.
- `library.function` read as a value is a hidden function of the module,
  made once for each library, function and `Callable` type, whose body calls
  the C function. Its parameters are those of the `Callable` its context
  expects. Without one, each is the one type its `argtypes` entry takes:
  `int` for an integer, `float` for a floating type, `bytes | None` for
  `c_char_p`, `str | None` for `c_wchar_p`, `bytes` for `c_char`, `str` for
  `c_wchar` and a structure's objects for a structure. Its object is of type
  `_FuncPtr`, which `repr` writes as CPython does, and its `__name__` is the C
  name.
- `copy.copy` and `copy.deepcopy` of a function value raise CPython's
  `ValueError`; `copy.copy` of a library gives a new object of the same
  library, and `copy.deepcopy` raises the `ValueError` CPython raises once a
  function of the library has been read, which TyPy raises always.
- Reading a function through `ctypes.CDLL`, `argtypes`, `restype`,
  `errcheck` or `_handle` as values, and a call through `ctypes.CDLL` that
  the libraries declare differently, are planned for 1.0 (FFI-16).
  Assigning `argtypes`, `restype` or `errcheck` other than at module level
  stays E0430 under FFI-02.

## Consequences

- A call costs what it cost before FFI-09, and a library value costs one
  pointer.
- A program with two libraries that calls a function through `ctypes.CDLL`
  declares it on both, which CPython does not ask.
- `hash` of a function value is that of its object, where CPython raises
  `TypeError`, since a `Callable` the checker accepts as a key is hashed
  without a test.
- `type()` of a function value writes `<class 'ctypes._FuncPtr'>`, where
  CPython names the class `CDLL.__init__.<locals>._FuncPtr`.
- `copy.deepcopy` of a library none of whose functions was read raises
  `ValueError`, where CPython copies it.

## Related requirements

FFI-09, FFI-16, FFI-01, FFI-02, ADR-0047, ADR-0077.
