# ADR-0165: Write the C function of each callback when the program is built

## Status

Accepted

## Date

2026-11-29

## Context

A C function such as `qsort` or a library's event loop takes a pointer to
a function it calls back. In CPython, `ctypes.CFUNCTYPE(restype,
*argtypes)` makes the class of such pointers, and calling the class with
any Python callable makes a callback. CPython asks `libffi` for a closure:
a piece of machine code made while the program runs, which receives the
C arguments, finds the callable through a pointer it carries, converts
the arguments, calls the callable and converts its result back.

TyPy compiles a program ahead of time, calls C functions directly
(ADR-0047), and makes no machine code while a program runs. FFI-06
accepts `CFUNCTYPE` callbacks.

A C caller passes a callback nothing but its arguments. The C function it
calls must find the program's function without a context pointer, unless
it is made while the program runs.

## Options considered

1. **Closures made while the program runs, as `libffi` makes them.** Any
   callable would do, as in CPython. The runtime would write machine code
   for each architecture into memory it then makes executable, which
   macOS allows only with a special mapping, and which a hardened system
   may refuse.
2. **A C function written when the program is built, for each place the
   program makes a callback of a function known then.** Each callback is
   one function of the program, so its C function calls it directly. A
   callable known only when the program runs, such as a closure or a
   bound method, cannot have one.
3. **A fixed pool of C functions per prototype, each reading its callable
   from a slot.** Any callable would do, up to the size of the pool, past
   which making a callback would fail.

## Decision

Option 2.

- `CData::Function` holds the `Prototype` of a `CFUNCTYPE` class, a
  pointer the size of an address. The declarations reader reads the class
  as it reads `POINTER`, so a name bound to one stands in `argtypes`,
  `restype`, `_fields_` and annotations. Calling the class with no
  argument makes a null function pointer.
- Calling the class with a function makes a callback of a hidden function
  whose parameters have the types a C function's results of the
  prototype's parameter types have, and whose body returns the call of
  the function as the type the result converts from without a test. Type
  errors of the call are reported where the callback is made.
- The function is one the module binds as a function, a class or a
  built-in, a function of a module, a static method, a C function, or a
  `lambda` that reads no variable of the function around it. A callback
  of anything else, which needs a closure made while the program runs, is
  planned for 1.0 (FFI-16).
- Code generation writes `typy.callback.N` with the prototype's C types.
  It converts each argument as a C function's result converts, calls the
  hidden function, releases what it converted, and converts the result as
  an argument is converted. An exception is written as CPython 3.15 writes
  one a callback raised, `Exception ignored while calling ctypes callback
  function <function NAME at 0x...>:` and the report, and C gets zero.
- A callback object is a `ctypes` object whose buffer holds the address of
  that C function, and passes the address, as a pointer passes its own. A
  call through a function pointer object calls the address it holds with
  the prototype's conversions, and raises `ValueError: NULL pointer
  access` when the address is null.
- A prototype that takes a structure, or returns a structure, a pointer, a
  string or a character, and the `use_errno` and `use_last_error`
  keywords, are planned for 1.0 (FFI-16).

## Consequences

- A call into a callback costs one direct call and the conversions, with
  no lookup of the callable.
- A callback lives as long as the program, so a program need not keep a
  reference to it, which CPython asks to keep the closure alive.
- C gets zero from a callback that raised, where CPython leaves the result
  unset, and a call through a null function pointer raises where CPython
  ends the process.
- `type()` of a function pointer object writes
  `<class 'ctypes.CFunctionType'>`, where CPython names the class
  `CFUNCTYPE.<locals>.CFunctionType`.

## Related requirements

FFI-06, FFI-16, FFI-02, FFI-03, ADR-0047, ADR-0048, ADR-0164.
