# ADR-0158: Read Self inside another type as the class that declares it

## Status

Accepted

## Date

2026-11-28

## Context

ADR-0113 reads `typing.Self` in an instance or a class method's
parameters and result as the class a call is made through. A value
passes where `Self` is declared when it is `self`, a parameter declared
`Self`, or what a method returning `Self` gives through one of them; a
call's result is read as the class of what it is made through, after
the test of its class that `typing.cast` makes (ADR-0091). TYP-36 adds
`Self` in a static method, in a generic or a protocol class, in an
attribute's annotation, and inside another type, such as `list[Self]`.

TyPy holds an instance of any class as a pointer to its object, and
compiles a method's call on a value of a known class to that class's
method. A value of a class read as a derived class without a test would
read fields and methods the object does not have. Python type checkers
let a program write through a base class's view of a derived instance:

```python
from typing import Self


class Tree:
    def __init__(self) -> None:
        self.kids: list[Self] = []


class Labelled(Tree):
    def label(self) -> str:
        return "labelled"


tree: Tree = Labelled()
tree.kids.append(Tree())
```

mypy accepts this. If `Labelled().kids` were a `list[Labelled]`, a list
read earlier through a `Labelled` would now hold a `Tree`, and a read of
an item would take it for a `Labelled` with no test.

## Options considered

1. **Read `Self` everywhere as the class a call or a read is made
   through,** as type checkers do. A plain `Self` is tested once when it
   is read, but an item of a list is read without a test, so the program
   above reads a `Tree` as a `Labelled`.
2. **Read `Self` inside another type as the class that declares it,**
   and a plain `Self` or `Self | None` as the class a call or a read is
   made through, after the test of its class. A value never takes a
   class it is not without a test.
3. **Test each item when a container is read through a derived class.**
   The test costs a pass over the items for each read, and a write
   through the base class's view after the read still breaks the items'
   class.

## Decision

Option 2.

- **Where `Self` may stand.** In the parameters and the result of any
  method, a static method among them, in the annotations of a method's
  body and of the class's attributes, in the class body or in a method,
  and inside another type there, such as `list[Self]`, `dict[str, Self]`
  or `tuple[str, Self]`. In a generic class it is the class with its
  type parameters, which each copy gives its own type arguments; in a
  protocol it is the class that satisfies the protocol. Anywhere else
  it names no class, E0435. The default of an attribute declared with
  `Self`, which the class itself holds, is a value of that class.
- **Inside the body.** An expression's type is never `Self`, as in
  ADR-0113. `self_bearing` gives the type declared with `Self` that a
  value has: the method's instance, a variable or a parameter declared
  with `Self`, an attribute so declared read through a value of `Self`,
  what a method gives through one, an item of a list or a dict declared
  with `Self` as its items, a variable a captured name holds, and a
  call of a function nested in the method. A variable first assigned a
  value of `Self`, the target of a loop over items of `Self`, and an
  attribute `__init__` first assigns a value declared with `Self` take
  that type, as mypy reads them. A value where a plain `Self` is
  declared that is none of these is E0433; the items of a display where
  `list[Self]` is declared are checked the same way.
- **Through a call or a read.** A parameter's `Self`, plain or inside
  another type, is the class of what the call is made through, so an
  argument is a value of that class; a call of a class reads the
  parameters of its `__init__` with the class it makes, and a static
  method called through a class with that class. A result, a property or
  an attribute that is a plain `Self` or `Self | None` is read as that
  class after the test of its class. Inside another type, a result or an
  attribute is read as the class that declares the method or the
  attribute. An attribute declared with `Self` written through other
  than `self` takes values of the class it is written through.
- **A protocol.** A class satisfies a member that names `Self` when its
  own member fits with `Self` on both sides read as that class. The
  protocol's dispatcher gives a member's `Self` result as a protocol
  value, and passes an argument where the class's member takes `Self`
  after the test of its class, since any value of the protocol may be
  given there.

## Consequences

- `Self` is accepted wherever PEP 673 accepts it, and in a static method,
  where PEP 673 rejects it and the call gives the class it is made
  through.
- `Labelled().kids` is a `list[Tree]`, where mypy reads `list[Labelled]`,
  so a method of `Labelled` called on one of its items is refused. The
  program writes the annotation in the derived class, or tests the item
  with `isinstance`.
- A plain `Self` read through a derived class costs one test of the
  class, as a call does since ADR-0113.
- A program that stores an instance of the base class in a `Self`
  attribute of a derived instance, through the base class's view, which
  mypy accepts, raises `TypeError` where that value is read as the
  derived class, as a wrong `cast` does (ADR-0091). CPython goes on with
  a value its annotation does not allow.
- A call through a protocol value whose member takes `Self`, given a
  value of another class that satisfies the protocol, raises `TypeError`
  before the member runs, where CPython calls the member with it.
- The items TyPy checks where `Self` is declared inside another type are
  those of a display; an item added by a method, such as `append`, is
  checked only by the type of the method's parameter, the class itself.

## Related requirements

TYP-36, TYP-30, TYP-24, ADR-0113, ADR-0134.
