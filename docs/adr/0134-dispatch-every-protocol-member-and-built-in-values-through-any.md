# ADR-0134: Dispatch every protocol member, and built-in values through Any

## Status

Accepted

## Date

2026-11-26

## Context

ADR-0041 holds a protocol value as an object and reaches its methods and
attributes through dispatchers, functions whose bodies switch over the classes
that satisfy the protocol. It left for later what GEN-17 asks for in 0.13: a
protocol named in its own methods' signatures; an attribute assigned through a
protocol value; properties, static methods, class methods, class variables and
defaults in a protocol; a class derived from a protocol; and a value of a
built-in type held as a protocol.

PEP 544 gives the rules type checkers follow. A property in a protocol is
satisfied by an attribute or a property; a member whose body is `...`, `pass`,
a docstring or `raise NotImplementedError` is abstract for a class that names
the protocol as its base; and built-in types satisfy a protocol by the members
typeshed gives them. CPython makes an instance of a class derived from a
protocol even when a member is left out, and calling that member returns
`None`.

## Options considered

1. **One dispatcher for each member, of each kind.** Every member a protocol
   declares gets a dispatcher: a setter for an attribute, a getter and a
   setter for a property, and for a static or a class method one that takes the
   protocol value first and calls the member of the object's class without it,
   or with the class. Built-in values reach the member through an arm that runs
   when no class's test holds and uses the value as an `Any` value, which
   TYP-25 binds by the value's type (ADR-0125).
2. **Tables of members carried with each value**, as ADR-0041 set aside: a
   built-in value would need a table made where it is converted.
3. **Built-in values through a switch of their own.** A dispatcher would test
   each built-in type the program converts to the protocol. Collections such as
   `list[int]` and `list[str]` differ only by the item kind the runtime records,
   which the `Any` machinery already tests.

## Decision

Option 1.

- **Fits.** A class satisfies a property by an attribute or a property of a type
  the protocol's accepts, and of the same type with a setter when the protocol
  has one; a static method, a class method and a class variable by one of the
  same kind. While a pair is checked it is taken to fit, so a protocol may name
  itself in its methods' signatures; a method whose parameter names the
  protocol takes its values through the copy for them.
- **A derived class.** A class may name a protocol as its base. It inherits the
  protocol's members with bodies of their own, which are checked with the
  instance as a protocol value, and its defaults. A member whose body is
  trivial is abstract, so making an instance of a class that leaves one out is
  E0404, as type checkers refuse it. A protocol value and an instance are one
  address, so a method table slot may hold either (TyIR verifier).
- **Built-in values.** The values of a built-in type satisfy a protocol when a
  hidden function that reads or calls each member on such a value checks, a
  special method through its operator or built-in function: `__len__` through
  `len`, `__add__` through `+`. A protocol with attributes, static methods,
  class methods or class variables is not satisfied by a built-in value. A
  parameter makes a copy for the built-in type, as for a class; a value held as
  the protocol is the object, and each dispatcher calls, after every class's
  test, a hidden function that uses the member on the value as an `Any` value.

## Consequences

- `size([1, 2])` with `def size(item: HasLen)` and `x: Upper = "abc"` run as in
  CPython; `x: HasLen = 5` is E0402, whose help names the member.
- A class derived from a protocol that leaves a member with a trivial body out
  is refused where CPython makes it; through a `type[C]` value the call raises
  `TypeError`, as for an abstract class (CLS-45).
- A dispatcher of a protocol a built-in value is held as tests each class first,
  so a built-in value costs a test for each satisfying class before its arm.

## Related requirements

GEN-17, GEN-04, GEN-10, CLS-45, TYP-25, ADR-0041, ADR-0125, ADR-0129.
