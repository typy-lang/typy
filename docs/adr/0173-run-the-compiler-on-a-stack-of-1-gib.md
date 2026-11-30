# ADR-0173: Run the compiler on a stack of 1 GiB

## Status

Accepted

## Date

2026-11-30

## Context

ADR-0020 bounds a program's nesting at `MAX_DEPTH`, 25000 levels, and runs
the compiler on a thread whose stack holds that depth: 512 MiB. The
compiler's passes recurse over the syntax tree, so the stack a program
takes grows with its nesting and with the size of each pass's frames.

The end-to-end test that builds a program nested 22685 levels deep, the
deepest any oracle version compiles, overflowed the stack of a debug
build on the AArch64 and macOS runners of CI on 2026-11-30. A debug build
on x86-64 needs between 448 and 512 MiB for the same program, so the
frames that 0.13's checker adds left no margin, and the larger frames of
AArch64 passed the limit. A release build takes a fraction of that.

## Options considered

1. **A stack of 1 GiB.** The memory is reserved, not taken: a program
   takes only what its nesting uses, so a shallow program costs nothing
   more.
2. **Smaller frames in the recursive passes,** such as moving the large
   locals of the checker's `expression` out of its frame. It helps every
   build, but each pass needs study, and a later change can grow a frame
   again without a test on each host to show it.
3. **A lower `MAX_DEPTH`.** It would refuse programs CPython compiles,
   against LEX-11.

## Decision

Option 1. `typy` and the fuzz target run the compiler on a thread with a
stack of 1 GiB.

## Consequences

- A debug build on AArch64 and macOS compiles the deepest program CPython
  compiles; x86-64 keeps a margin of about half the stack.
- A process reserves 1 GiB of address space for the compiler's thread,
  which a 64-bit host has; no more memory is taken.
- Smaller frames in the recursive passes remain worth doing, and the
  end-to-end test on each runner shows when a change needs them.

## Related requirements

LEX-11, NFR-09, ADR-0020.
