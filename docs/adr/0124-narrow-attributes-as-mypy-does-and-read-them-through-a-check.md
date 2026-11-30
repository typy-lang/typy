# ADR-0124: Narrow attributes as mypy does, and read them through a check

## Status

Accepted

## Date

2026-11-24

## Context

TyPy narrows a variable of type `T | None` after a test (TYP-13), but not
an attribute. The 0.12 corpus report counts 17 modules whose first
refusal is E0411 or E0412 on an optional (OI-51), and 30 modules of the
corpus hold such a refusal. Each passes `mypy --strict`, which narrows
attributes:

- by a test: `if self.left: yield from self.left`, or
  `self.left.depth() if self.left else 0`;
- by an assignment: `root.left = Node(2)` and then
  `root.left.left = Node(4)`;
- in a loop: `while node.next is not None: node = node.next`;
- and `items or []` of an optional, which mypy types without `None`.

mypy narrows a member expression such as `node.left` until an assignment
to it or to what it is read from, and a call does not end the narrowing.
That is unsound: a call may set the attribute back to `None`. TyPy's
narrowing of a variable is sound, since no call can assign a local
variable that is not captured. A read that trusted an unsound narrowing
would read an object where `None` is held, which TyPy's memory safety
forbids (STD-04).

## Options considered

1. **Keep attributes un-narrowed.** The corpus modules stay refused, and
   a program needs a local variable for each test.
2. **Narrow attributes as mypy does and trust the narrowing.** A call that
   resets the attribute leaves TyPy reading `None` as an object.
3. **Narrow attributes as mypy does, and read a narrowed attribute through
   a check** that raises CPython's exception for the use when the
   attribute holds `None`.
4. **Narrow attributes only until a call.** Sound without a check, but
   `root.right.left = TreeNode(15)`, whose constructor call comes between
   the assignment of `root.right` and its read, stays refused.

## Decision

Option 3, chosen by the project on 2026-11-24.

- An attribute path is a variable followed by attributes, such as
  `node.left` or `self.tail.right`. A test narrows a path as it narrows a
  variable: `is not None`, a failed `is None` test and a truth test, in
  `if`, `while`, `assert`, conditional expressions, `and`, `or` and after
  a branch that leaves. Assigning a path a value that is not `None`
  narrows it. `isinstance` narrows a variable alone.
- An assignment to the path, to a path it is read through, or to its
  variable ends the narrowing, as mypy ends it. An assignment of the
  attribute through an object that is no path, such as `other().next =
  None`, ends every path through that attribute. A loop whose body
  assigns an attribute of the same name, or the variable, ends the
  narrowing for the whole loop, since the body runs again after the
  assignment. A call does not end it.
- Each read of a narrowed path reads the attribute and tests it for
  `None`. When a call has set it back to `None`, the read raises
  CPython's exception for the use: `AttributeError: 'NoneType' object
  has no attribute 'x'` for an attribute or a method of it, and
  `TypeError: 'NoneType' object is not iterable` for a loop, a `yield
  from` or unpacking. Any other use, such as passing the value on or an
  operator, raises `TypeError: the attribute 'x' is None`.
- `a or b` of an optional `a` gives `b` when `a` is `None`, so when `b` is
  never `None` the result has the type `a` holds, as mypy types it. The
  operands of `and` and `or` keep one type (EXP-09). An empty display
  after the optional, as in `items or []`, takes the type it holds.

## Consequences

- The attribute patterns of the corpus check, and memory safety holds: no
  read takes `None` for an object.
- A narrowed read costs one test for `None` and a branch the processor
  predicts.
- A program in which a call resets a narrowed attribute and then uses the
  value other than by an attribute, a method or iteration raises where
  CPython goes on with `None`, as a wrong cast does (ADR-0091). mypy
  accepts such a program, though the type it gives the attribute is
  wrong there.
- A variable assigned `a or b` now has the type `a` holds, so assigning
  `None` to it later is refused (TYP-03), as mypy refuses it.

## Related requirements

TYP-38, TYP-13, EXP-09, STD-02, STD-04, OI-51, ADR-0091.
