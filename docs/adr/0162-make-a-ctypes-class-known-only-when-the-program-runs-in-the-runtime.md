# ADR-0162: Make a ctypes class known only when the program runs in the runtime

## Status

Accepted

## Date

2026-11-28

## Context

Each `ctypes` class a program uses is a descriptor the compiler emits once
(ADR-0048): its name, kind, size, item class and length. An object points
to its class, and every operation reads the size, the length and the item
class there. Until 0.13 the compiler knew every class, because an array's
length had to be an integer literal.

FFI-10 accepts an array whose length is known only when the program runs,
such as `(ctypes.c_double * count)()`, and `create_string_buffer`, whose
length depends on its arguments. Such a class can also be an item of
another class, as in `(ctypes.c_int * n) * 2` or `POINTER(c_int * n)`.

CPython makes each array class and each pointer class once, keeps it in a
cache keyed by its item class and length, and gives it back on the next
request. So `(c_int * n) is (c_int * 3)` is `True` when `n` is 3, and
`isinstance(x, c_int * n)` is true for an array of three `c_int` made from
a literal.

Declarations are different. A structure's `_fields_` and a C function's
`argtypes` fix a layout and a call when the program is compiled
(ADR-0047, ADR-0049), so their classes must be known then.

## Options considered

1. **Keep every class known when compiling.** A length that is not a
   literal stays refused. Valid programs that size a buffer from their
   input cannot compile.
2. **One class per item type, with the length in the object.** An array
   object would carry its length, and `type()` would give a class without
   a length. `type(a).__name__`, `sizeof(T)` of the class, `isinstance`
   and the identity of classes would differ from CPython's.
3. **The runtime makes the class when it is first needed and keeps it,
   as CPython does, and the program registers the classes the compiler
   emitted, so a class made while running is the emitted one when they
   agree.**

## Decision

Option 3.

- `CData::Array` holds an optional length. A class that holds an array
  without a known length is made by the program as it runs:
  `typy_rt_cdata_array_class(item, length)` for `T * n` and
  `typy_rt_cdata_pointer_class(item)` for `POINTER(T)`. Each class made
  this way is immortal and kept in one list, which threads extend with a
  compare-and-swap, so a request with the same item and length gives the
  same class.
- At the start of the program's entry, code generation passes the runtime
  a list of the array and pointer classes it emitted. A class requested
  while running is first looked up there, so `(c_int * n) is (c_int * 3)`
  holds as in CPython.
- An object made from a class value reads the class from the value
  (`CDataExpr::NewOf`), and `sizeof` of such a class reads its size when
  the program runs (`CDataExpr::ClassSize`).
- Writing an array, a structure or a pointer into an item, a field or a
  pointer compares the classes by shape when the program runs, since two
  classes known only then may differ in length, and raises CPython's
  `TypeError` when they do.
- A declaration's array length is still known when compiling: an integer
  literal, a name declared `Final` at module level before it, or `+`,
  `-`, `*` and `//` of those. `Final` keeps the name from being assigned
  again, so the layout fixed when compiling is the one the program reads.

## Consequences

- Programs that size a buffer when they run compile and behave as under
  CPython, including the identity of their classes.
- An array class holds the module of the code that made it first. The
  compiler names its own array classes `__main__`, so when a program both
  calls `create_string_buffer(3)` and writes `c_char * 3`, the class is
  named `__main__.c_char_Array_3` even where CPython, having run
  `create_string_buffer` first, names it `ctypes.c_char_Array_3`.
- The list of classes made while running grows with each distinct item
  and length, as CPython's cache does, and is never freed.
- Every write of an array, a structure or a pointer makes one comparison
  of classes more, which also makes those writes safe when a program is
  built from modules compiled apart (MOD-16).
- A structure field or a C function's parameter cannot be of a class made
  while running; such a declaration is E0430, with a help that names
  `Final`.

## Related requirements

FFI-03, FFI-10, MOD-16, ADR-0047, ADR-0048, ADR-0049.
