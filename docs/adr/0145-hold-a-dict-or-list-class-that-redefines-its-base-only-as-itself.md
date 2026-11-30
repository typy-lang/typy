# ADR-0145: Hold a dict or list class that redefines its base only as itself

## Status

Accepted

## Date

2026-11-26

## Context

ADR-0143 makes an instance of a class derived from `dict` or `list` a
dict or a list object that names its class, held where its base is
declared, and lets the class define `__missing__`, `__repr__`, `__str__`,
`__eq__` and `__init__`, refusing any other method of the base defined
again. It held that `repr` and `==` read the class the object names.
They do where the value is held as the class, in a container, or as
`Any`; where it is held as the built-in, typed code calls the runtime's
own `dict` and `list` functions, so `print(d)` of a `d: dict[str, int]`
that holds such an instance printed the dict, not what the class's
`__repr__` gives, as CPython prints.

`collections.Counter`, `OrderedDict` and `defaultdict` (LIB-35) define
`update`, `copy`, `popitem`, `__delitem__`, `|` and `|=` again, and
`Counter.update` counts the items of an iterable where `dict.update`
takes pairs, so a call through the built-in type gives another result.

## Options considered

1. **Dispatch each such method through the class the object names.**
   Every `repr`, `==`, method call and operator on a `dict` or a `list`
   tests the object's class first. Typed code pays for it on every dict
   and list, and a call through the built-in may pass arguments the
   class's method does not take, such as pairs to `Counter.update`.
2. **Hold a class that defines a method of its base again only as
   itself.** Typed code reaches such an instance through its class, so
   its own methods run; where the built-in is declared it is refused, at
   compile time.
3. **Keep refusing those methods.** `Counter`, `OrderedDict` and
   `defaultdict` cannot be written.

## Decision

Option 2, which supersedes ADR-0143. A class whose base is `dict[K, V]`
or `list[T]`, written with its type arguments, makes instances that are
dicts or lists: a dict object, or a list object, that names the class in
a field a plain one leaves null, followed by the class's own attributes.
It has the base's methods and operations, with the base's type
arguments, and a class derived from it derives from the built-in too.

The class may define `__init__`, which may call `super().__init__(...)`,
`__missing__` for a `dict`, methods of its own, and the base's methods
and operators again, such as `update`, `copy`, `__delitem__`, `__or__`,
`__repr__` and `__eq__`. It may not define `__getitem__`, `__setitem__`,
`__iter__`, `__len__`, `__contains__` or `__bool__` again: typed code
reads and writes the items of an instance, and iterates over it, as the
built-in does, wherever the instance is held. Nor may it define `__eq__`
without `__ne__`: CPython's `!=` of such a class finds the built-in's
`__ne__` and compares as the built-in, not through `__eq__`. Those are
E0201 until a release that dispatches item access and `!=` through the
object's type.

An instance of a class that defines none of its base's methods again is
held where the base is declared, the same object. One of a class that
defines any again, itself or through a base, is held as its class, as
`Any`, as `object`, and as an iterable, a collection, a container or a
reversible, which read its items only; where its base or another
abstract collection is declared it is E0404. `print`, `repr`, `str`,
`==` and every method call reach the class's own methods, through `Any`
too, since a call through `Any` tries the program's classes before the
built-in.

A read `d[key]` of a dict, also one declared as `dict`, calls the
`__missing__` of the class the dict is an instance of for a missing key,
in a program with such a class; so does `d[key] op= value`.

## Consequences

- `Counter`, `OrderedDict` and `defaultdict` are written in typed Python
  as dict classes with CPython's methods. A program passes one where
  `dict` is declared as `dict(counts)`, a copy, as typeshed's own
  `# type: ignore[override]` on `Counter.update` marks the difference.
- A dict or list class of the program that only adds methods, or
  defines `__missing__`, passes where its base is declared, as under
  ADR-0143.
- Each dict and list operation of the program costs what it cost.

## Related requirements

CLS-48, CLS-49, CLS-04, LIB-35, TYP-25, ADR-0012, ADR-0024, ADR-0143.
