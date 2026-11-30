# ADR-0168: Write Python lines as DWARF, declaring variables by one LLVM call

## Status

Accepted

## Date

2026-11-29

## Context

CLI-34 asks that `-g` write DWARF debug information whose lines are the
program's Python lines, and that `-C debuginfo=0`, `1` or `2` set its
level (ADR-0104). A TyPy executable has no debug information of its own
today: a debugger shows the runtime's functions and the program's symbols,
such as `_TY8__main__5scale`, but no line of the program and no variable.

Each TyIR instruction carries the span it came from, for the traceback
entries of ADR-0004, and each local variable is a slot that keeps its
Python name. The checker records the span of each function's definition.
So the lines and the variables are known when code is generated.

Three facts decide how the variables are written:

- An `int` is a tagged word: an inline value holds the number shifted
  left by one with the lowest bit set (ADR-0102). A debugger that reads
  the word shows 85 for 42.
- LLVM 23 declares a variable with a debug record, not an instruction.
  inkwell 0.11's `insert_declare_at_end` wraps the record LLVM returns as
  an instruction. Its own debug assertion then calls `LLVMIsAInstruction`
  on the record and fails, so every test build that declares a variable
  through it panics. LLVM's C API has the call
  `LLVMDIBuilderInsertDeclareRecordAtEnd`, which returns the record.
- Every compiler crate forbids `unsafe` code (ADR-0106), and a call through
  `llvm-sys` is `unsafe`.

The runtime's bitcode, which `-C inline-runtime=yes` links (ADR-0167),
gives its DWARF version 4 with LLVM's module flag behaviour `Max`, and two
modules link only when their behaviours for a flag agree.

## Options considered

For the variables of level 2:

1. **One `unsafe` call.** typy-codegen denies `unsafe` code instead of
   forbidding it, and one function allows it for
   `LLVMDIBuilderInsertDeclareRecordAtEnd`, with the pointers inkwell
   gives. `llvm-sys` 231, which inkwell already uses, becomes a direct
   dependency.
2. **No variables until inkwell offers a sound call.** Level 2 writes the
   same as level 1, and the variables move to a later release.

For an `int` variable:

1. **A DWARF expression that decodes the word:** `DW_OP_deref,
   DW_OP_constu 1, DW_OP_shra, DW_OP_stack_value`, so a debugger shows the
   number an inline word holds.
2. **The word as it is,** with a type that says it is tagged.

## Decision

Option 1 for the variables, chosen by the project on 2026-11-29, and
option 1 for an `int`.

- `-C debuginfo=0` writes nothing, the default at every level, as `clang`
  and `rustc` do without `-g`. `1` writes a compile unit, a subprogram for
  each function at the line of its definition, and the Python line and
  column of each instruction. `2`, which `-g` gives, adds each local
  variable under its Python name. `-g` with another level is wrong usage.
- The compile unit's language is DWARF's `DW_LANG_Python`, and its
  producer `typy` and its version. Its directory is the project's root
  made absolute, so a debugger finds `app.py` and `pkg/tools.py` from any
  directory. A function is named by its `__qualname__`, such as `scale`,
  `Point.__init__` or `<module>`, and placed at the first line of its
  definition, the first decorator for a decorated one. A function the
  compiler makes without a definition takes the line of its first
  instruction.
- An `int` or an optional `int` variable shows the number through the
  expression above, and a `float` and a `bool` their values. An object is
  a pointer to a structure named after its class or its built-in type,
  such as `Point` or `str`. A tuple is a structure of its items `_0`, `_1`
  and on, in the order the target lays them out. The compiler's own slots,
  whose names start with `$`, are left out.
- The module flags are "Debug Info Version" 3 with behaviour `Warning` and
  "Dwarf Version" 4 with behaviour `Max`, the runtime bitcode's, so `-g`
  and `-C inline-runtime=yes` build together. inkwell names no `Max`
  behaviour, so that flag is added as a metadata node.
- A release build strips debug information, as before, unless the build
  asks for it: `--release -g` keeps it, and on macOS writes the `.dSYM` a
  debug build writes (ADR-0056). The level joins the key of `typy run`'s
  cache.
- `dwarf::declare::at_end` is the one function of the compiler crates
  that allows `unsafe`, with a `SAFETY:` comment. This narrows the
  consequence of ADR-0106 that every compiler crate forbids `unsafe` code;
  the others still do.

## Consequences

- gdb stops at `break app.py:7` and at `break scale`, and prints `count`
  as 2. It lists the variables with `info locals`, and shows each frame as
  `scale () at app.py:7`. At `-O1` and above, a breakpoint may move to a nearby
  line and a variable may be optimised out, as in C.
- A large `int` shows its address shifted right by one, and `None` in an
  optional `int` shows 0. An `int` item of a tuple shows its tagged word,
  since an expression applies to a whole variable. A variable after its
  last use may show 0, since TyPy empties the slot then.
- A build with `-g` records the project's absolute directory, so two such
  builds of one program in two directories differ. A build without `-g`
  stays the same bytes anywhere (NFR-06).
- The one `unsafe` call is reached by every test that builds with `-g`.
  When inkwell returns the record soundly, the call moves to inkwell and
  typy-codegen forbids `unsafe` code again.

## Related requirements

CLI-34, CLI-05, CLI-31, NFR-06, ADR-0004, ADR-0056, ADR-0102, ADR-0104,
ADR-0106, ADR-0167.
