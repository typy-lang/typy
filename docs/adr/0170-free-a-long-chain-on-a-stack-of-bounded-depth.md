# ADR-0170: Free a long chain on a stack of bounded depth

## Status

Accepted

## Date

2026-11-29

## Context

MEM-01 frees an object when its last reference goes. The runtime does it in
`typy_rt_decrement`: it releases the references the object holds, then
frees it. A reference whose count reaches zero there frees its object in
turn, inside the first release. A chain of objects, each holding the next,
is therefore freed by one call nested as deep as the chain is long.

A chain of 100000 instances linked through an attribute, or of 300000
lists, dicts or tuples that each hold the next, overflowed the main
thread's 8 MiB stack, and the program died with a segmentation fault where
CPython goes on. CPython bounds the same recursion with its "trashcan": a
deallocation nested deeper than a limit puts the object on a list, and the
outermost deallocation frees what is on the list.

## Options considered

1. **Bound the nesting, as CPython's trashcan does.** A counter of nested
   releases, and a list of the objects reached past the bound, which the
   outermost release frees one at a time.
2. **Never nest.** Each type's release puts the objects whose count
   reaches zero on a list instead of freeing them, and one loop frees
   everything. Every type's release changes, and the order in which a
   structure's parts are freed changes with it, which FUN-11 makes visible
   through the generators a structure drops.
3. **A larger stack.** It moves the limit, but a longer chain still
   overflows.

## Decision

Option 1.

- `refcount::deferred` keeps the depth of the releases in progress and the
  objects that wait, in a `ProgramCell`, since programs are single-threaded
  up to 1.0 (A-03).
- A release that would nest deeper than `DEPTH`, 32, keeps its object on
  the list instead. 32 levels of the release functions fit well within the
  64 KiB of stack the recursion check leaves free: the MEM-01 conformance
  test, which frees chains of 300000 links, runs with a main stack of
  32 KiB, built for debug and for release. So a release never overflows the
  stack, even at the recursion limit.
- When the outermost release has freed its object, it takes the objects
  that wait, last in first out, and frees each in turn, at a depth of one,
  so they may nest and wait again.
- The list grows by doubling through the program's allocator, and running
  out of memory there ends the program as any allocation does.

## Consequences

- A chain of any length is freed. A chain of one million lists is freed in
  0.43 seconds in the runtime's tests.
- A structure nested no deeper than 32 is freed in the same order as
  before. Past that depth the parts that wait are freed after the rest of
  the outermost release, as in CPython. CPython's trashcan has another
  bound, so a generator dropped more than 32 levels deep may close at
  another moment than in CPython (FUN-11).
- Every release reads and writes the counter, a few instructions on the
  path of every object freed.

## Related requirements

MEM-01, FUN-11, A-03, ADR-0001.
