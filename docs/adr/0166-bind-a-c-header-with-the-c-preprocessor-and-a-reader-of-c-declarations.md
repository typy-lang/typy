# ADR-0166: Bind a C header with the C preprocessor and a reader of C declarations

## Status

Accepted

## Date

2026-11-29

## Context

FFI-07 asks that a C header become a module of `ctypes` declarations. A
program then imports the module and calls the library through it, under
CPython and under TyPy alike (ADR-0047, ADR-0164). Writing the declarations
by hand repeats each function's prototype, each structure's fields and each
constant, and goes wrong when the header changes.

A header is C after the preprocessor: macros, conditional blocks and
`#include` lines decide what it declares. The headers of the C library it
includes use extensions of GCC and clang, such as `__attribute__`,
`__asm__` and `__extension__`, and inline function bodies. Tools for
CPython, such as `ctypesgen`, carry a C grammar of their own, or read the
syntax tree clang writes as JSON.

TyPy has two decisions to make: how the command is called, and how it reads
C.

## Options considered

For the command:

1. **A built-in command, `typy bind HEADER...`.** It shows in
   `typy --help`, and takes the name `bind` for good.
2. **A stage of `typy build`, `--emit bindings`.** It adds no name, but a
   header is no program to build.
3. **A tool of its own, `typy-bind`, reached through CLI-32.** The name
   stays a tool's, which another could replace.

For reading C:

1. **The C preprocessor the build links with, `cc -E -dD`, then a reader of
   the declarations of C.** No program is added: `typy build` needs `cc`
   already. The reader passes over what it does not know.
2. **The JSON syntax tree of clang.** It reads all of C exactly, but
   `typy bind` would need clang, which `typy build` does not.

## Decision

Option 1 for the command and option 1 for reading C.

- `typy bind HEADER... [--library NAME] [-o PATH] [-I DIR]
  [--define NAME[=VALUE]]` writes the module to `-o` or standard output.
  The crate `typy-bind` holds the work, and `typy-cli` calls it without the
  compiler's stages.
- The headers are included, by their absolute paths, in a unit `cc -E -dD -x
  c -` reads from standard input. The line markers of its output say which
  header each line comes from, and `-dD` keeps the `#define` lines.
- The reader reads declarations at file scope: functions, variables,
  typedefs, structures, unions with their bit fields and anonymous members,
  and enumerations, with integer constant expressions. It passes over
  attributes, `__asm__`, `__extension__` and function bodies, and a
  declaration it cannot read to its end, so one it does not know never
  stops the others.
- The module holds what the headers named on the command line declare,
  and each structure and union those declarations reach in other headers.
  Common typedefs of the C library, such as `size_t` and `uint32_t`, become
  `ctypes` classes without their system headers being read.
- The module's constants come first, then `library = ctypes.CDLL(...)`, a
  class for each structure and union, laid out by value before use, with a
  record a pointer reaches first declared and its `_fields_` assigned later,
  then an alias for each typedef, then the `argtypes` and `restype` of each
  function. The module is plain Python that CPython runs and TyPy compiles.
- A declaration with no `ctypes` form is left out with W0701, which names
  the reason: a function of a variable number of arguments, a variable,
  `long double`, a union passed by value, a function-like macro, a macro of
  no constant, and a name that is a Python keyword or the module's own.
  `-A`, `-W` and `-D` set its level; a denied one writes no module.
- A header that cannot be read is E0105, a missing `cc` E0701, and a header
  the preprocessor refuses E0704, with what the preprocessor wrote.

## Consequences

- `typy bind` adds no dependency: the C compiler that links a program
  reads its headers too.
- The reader knows the declarations headers hold, not all of C. A header
  that declares through macros the preprocessor does not expand, or with
  syntax the reader does not know, gives W0701 for those declarations.
- The module declares every function the headers declare, so a function the
  library does not export stops CPython when it imports the module, and the
  TyPy build when it links.
- A packed or aligned structure, a variable and a pointer to a function of
  a variable number of arguments are left out until TyPy has their
  `ctypes` forms (FFI-16).

## Related requirements

FFI-07, FFI-16, CLI-32, ADR-0047, ADR-0164, ADR-0165.
