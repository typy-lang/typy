# ADR-0152: Copy values by their runtime layout

## Status

Accepted

## Date

2026-11-27

## Context

LIB-33 asks for `copy.copy` and `copy.deepcopy` for a value of any type,
with the `memo` of `deepcopy` and a class's own `__copy__` and
`__deepcopy__`, given by the compiler (ADR-0121). CPython's `copy` finds
how to copy a value from its class: an atomic value, such as an `int`, a
`str`, a function or a class, is its own copy; a list, a dict, a set and
a `bytearray` copy themselves; a tuple's deep copy is new only when one
of its items changed; and any other object is made again from what its
`__reduce_ex__(4)` gives: its class, made without running `__init__`,
its attributes, and the items of a list or a dict it derives from. A deep
copy notes each copy in `memo`, keyed by `id`, before it copies the
object's parts, so a cycle ends and an object reached twice is copied
once, and it keeps each copied original in a list at `memo[id(memo)]`.
A generator, a file and a dictionary view cannot be copied, and raise
`TypeError` with CPython's text.

TyPy has no `__reduce_ex__` and no `id`, and a value is not always an
object: an `int`, a `float`, a `bool` and a fixed tuple are held as
words and bytes, and an object's type is its header and, for an
instance, its class's type object, whose descriptor lays out its fields.
Each list, dict and set records the kinds of its items. A function
written in Python cannot make an instance without running `__init__`,
nor read the fields of a class it does not know. `cast` to a type
parameter is refused (TYP-24), and a value held as `Any` does not
convert to an iterator, a generator or a view of a dict (TYP-25), so a
copy cannot come back to its type through `Any`.

## Options considered

1. **A copy function the checker writes for each type.** Each class gets
   a hidden copy method, called through the method table, and each
   collection type a function for its item type. Values held as `Any`
   or `object` would need every class's method at run time, and a
   program would grow by a function for each type it copies.
2. **One copier in the runtime over the layouts, reached through
   `_typy`.** `copy` is written in typed Python. Its functions pass the
   value as an `object`, which boxes a number or a fixed tuple, to
   `_typy.copy` or `_typy.deepcopy`, whose call has the type of the value
   copied. The runtime reads each object's header, its item kinds and
   its class's descriptor, the way it already releases and compares
   objects.
3. **A built-in module, as `math` is.** The checker would type each call
   and lowering would box and unbox around one runtime call. It gives
   the same copier as option 2 with more compiler code, and keeps
   `Error` out of Python source.

## Decision

Option 2. `copy` is a module of the standard library written in typed
Python, giving `Error`, its older name `error`, `copy(x: T) -> T` and
`deepcopy(x: T, memo: dict[int, Any] | None = None) -> T`. `_typy` gives
`copy(value: object) -> object` and `deepcopy(value: object, memo:
dict[int, Any] | None) -> object`, which the runtime's copier answers.

- The checker gives a call of `_typy.copy` or `_typy.deepcopy` the type
  of the value it copies, and lowering unboxes the runtime's object to
  that type without a test, since the copy is of the value's class. A
  type that holds a fixed tuple by value, which the runtime holds as a
  tuple object item by item, converts as an `Any` value does.

- The copier follows the order of CPython 3.15's `copy`. An atomic
  object is its own copy, with a reference of its own. A list, a dict, a
  set and a `bytearray` copy themselves with the item kinds they hold. A
  tuple object's deep copy is the tuple itself when no item changed.
- An instance, an exception and an instance of a class derived from
  `dict` or `list` are made of their class without `__init__`, their
  fields copied by the class's descriptor, as `_reconstruct` sets their
  `__dict__`, then the items of a derived `dict` or `list`, which the
  built-in sets as `dict` and `list` do.
- A deep copy notes each copy in the memo before it copies the parts of
  a list, a dict, an instance and a derived container, between an
  exception's arguments and its fields, and after the parts of any
  other object, as CPython does. The memo is a
  `dict[int, Any]` keyed by the objects' addresses as `int`s, and it
  keeps the copied originals in a list at the memo's own address. A
  program never makes such a key, since TyPy has no `id`.
- Each level of a deep copy checks the stack, as a recursive function
  does (FUN-02), so a structure nested past the stack's limit raises
  `RecursionError`.
- A class's own `__copy__` and `__deepcopy__` are two slots of its type
  object, which the copier calls before it copies the fields. The
  checker refuses either method unless it returns the class or `Self`,
  and `__deepcopy__` takes the memo as a `dict[int, Any]` or a
  `dict[int, object]`, which hold their values alike. An enum class has
  both, each returning the member, as CPython's `Enum` has them.
- An iterator is copied as CPython's `__reduce__` of it gives: over the
  same source at its position, or over the source's deep copy. An
  iterator of a set or a dict copies to a `list_iterator` over the items
  it has left, and an exhausted iterator to the type CPython gives, such
  as a `tuple_iterator` for an exhausted iterator of `bytes`.
- A bound method copies to a new bound method of the same function and
  instance, or of the instance's deep copy. A `slice` is its own shallow
  copy and a new `slice` when deep. A `ctypes` value copies its bytes; a
  `ctypes` value that holds a pointer raises `ValueError`, as CPython
  does, so the compiler marks each `ctypes` class that holds one.
- A generator, a dict view, a file, a module, a traceback and
  `sys.version_info` raise `TypeError` with CPython's text.
- The standard library's classes copy as CPython's do. `Fraction`,
  `re.Pattern` and `re.Match` are their own copies; `deque` and `Random`
  define `__copy__`, since a copy of their fields would share their items
  or the generator's state, and their deep copies copy the fields;
  `SystemRandom` and the views of `OrderedDict` raise CPython's errors.

## Consequences

- `copy.copy` and `copy.deepcopy` of an instance of any class, of a
  value held as `Any`, and of a class derived from `dict` or `list` give
  CPython's result, the class of the copy being the original's.
- A deep copy of a cycle ends, and shared objects stay shared, as in
  CPython.
- The memo holds an entry for each object the copy made and the list of
  originals. It has no entry for an instance's `__dict__` or for the
  temporary list of a set, which TyPy does not make; CPython's
  documentation treats the memo as opaque.
- An exception is copied without running its class's `__init__`.
  CPython calls the class with the exception's `args`, which runs an
  `__init__` of the class's own again; a program sees the difference
  only when that `__init__` gives `super().__init__` other arguments
  than its own or prints.
- A class derived from `dict` or `list` that defines `__setitem__` or
  `append` again gets its items set by the built-in's own method when it
  is copied; CPython calls the class's method.
- An instance of a subclass of `Fraction` is its own copy. CPython calls
  the subclass with the numerator and the denominator, which waits for
  calls of a class known only when the program runs (CLS-39, planned for
  0.14).
- The type object grows by two slots, which the runtime's types leave
  empty, and each `ctypes` class by a word that says it holds a pointer.
- `__getstate__`, `__setstate__`, `__reduce__` and `__reduce_ex__` of a
  class are not called; they come with `pickle`, planned after 1.0.
- `copy.replace`, which Python 3.13 adds, comes with the names of later
  versions (LIB-32).

## Related requirements

LIB-33, LIB-32, TYP-24, TYP-25, CLS-39, CLS-48, FUN-02, FFI-03,
ADR-0121, ADR-0127.
