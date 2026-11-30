# ADR-0143: Make an instance of a class derived from dict or list that built-in

## Status

Superseded by ADR-0145

## Date

2026-11-26

## Context

CPython lets a class derive from `dict` or `list`. `collections.Counter`,
`OrderedDict` and `defaultdict` derive from `dict`, so typed code passes a
`defaultdict` where `dict[str, list[int]]` is declared, as typeshed
allows, and `isinstance(counts, dict)` holds. Before 0.13 a class derived
from `object`, an exception class or a class of the program (CLS-04), and
`class Tally(dict[str, int])` was E0201. LIB-35 gives `collections` in
typed Python, which needs the three classes.

TyPy holds a `dict` as a dict object with typed storage for its keys and
values, and a `list` as a list object with typed items. An instance of a
class of the program holds its class's type object after the header, then
its attributes. Typed code reaches a dict's items through the dict
object's fields and the runtime's dict functions, never through a method
table.

## Options considered

1. **An object of the class that holds a dict.** The class gets the dict
   methods by delegation. `isinstance(c, dict)` is false, and a value
   cannot pass where `dict` is declared without a copy.
2. **A dict or list object that names its class, with the attributes
   after it.** The object is laid out as the built-in and keeps its type
   ID, so every operation of the built-in, typed or through `Any`, works
   on it unchanged and it passes where the built-in is declared as the
   same object; the class it names tells `type()`, `isinstance`, `repr`
   and `==` that it belongs to a class.
3. **A method table for every dict and list.** Each operation dispatches
   through the object's type, as CPython does, at a cost to every dict
   and list of the program.

## Decision

Option 2. A class whose base is `dict[K, V]` or `list[T]`, written with
its type arguments, makes instances that are dicts or lists: a dict
object, or a list object, that names the class in a field a plain one
leaves null, followed by the class's own attributes. Such an instance is
held where its base is declared, and it has the base's methods and
operations, with the base's type arguments. A class derived from it
derives from the built-in too.

Typed code that holds the value as the built-in runs the built-in's own
operations, as it is compiled for them. So the class may define the
methods CPython itself calls through the object's type and the runtime
can call too: `__missing__`, which a dict's `d[key]` calls for a missing
key, `__repr__`, `__str__` and `__eq__`, with `__init__`, which may call
`super().__init__(...)`, and methods of its own. Defining another method
the built-in has, such as `__setitem__` or `append`, would run where the
class is declared and not where the built-in is, as CPython never splits
it, so it is E0201 until a release that dispatches dict and list
operations through the object's type.

## Consequences

- `collections.Counter`, `OrderedDict` and `defaultdict` are written in
  typed Python as dict classes, which pass where `dict` is declared.
- A program's own dict or list class works as in CPython, with
  `__missing__` and its own text and equality.
- Each dict and list operation of the program costs what it cost; only
  `type()`, `isinstance`, `repr`, `==`, a missing key and `Any` read the
  class the object names.
- In a program with a class that defines `__missing__`, `d[key]` of a
  dict of that class's type tests for the key first and, for a missing
  one, calls the `__missing__` of the class the dict is an instance of,
  also where the dict is declared as the built-in; other programs read a
  dict as before.
- An override of another method of `dict` or `list` is refused until
  dict and list operations dispatch through the type.

## Related requirements

CLS-48, CLS-04, LIB-35, TYP-25, ADR-0012, ADR-0024.
