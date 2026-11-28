# ADR-0163: Compile a structure class's members as module functions of hidden names

## Status

Accepted

## Date

2026-11-29

## Context

A `ctypes.Structure` or `ctypes.Union` subclass is a C layout, and its objects
are `ctypes` objects over a C buffer (ADR-0048, ADR-0049). They are no instances
of a TyPy class: they have no attribute table, and their fields are read and
written at offsets the layout fixes.

FFI-11 accepts the rest of what a structure class body holds in CPython:
methods, properties, static and class methods, class variables, `__init__`,
`__repr__` and `__str__`, and classes derived from a structure class. Programs
use these to give a C structure a Python face, such as a `__repr__` or a method
that reads two fields.

## Options considered

1. **Make a structure class a TyPy class whose instances hold the C buffer.**
   Methods would come with the class machinery, but every field read, every C
   call and every pointer would go through a second object, and the object
   layout of 1.0 would change for every structure.
2. **Compile each member as a module function or variable of a name no program
   can write, and reach it from the class or its objects when the program is
   checked.** A method is a function whose first parameter is an object of the
   class; a class method's is the class. The call is direct, as a member is
   found in the class or its bases when the program is compiled.
3. **As option 2, with each call dispatched on the object's class when the
   program runs.** A member a derived class defines again would be reached
   through a base's object too, at the cost of a test of the class at every
   call.

## Decision

Option 2.

- The reader of `ctypes` declarations turns each member of a class numbered `N`
  into a module statement under the name `<structure N> name`: a method, a
  property's getter, a static method and a class method into a function, a
  property's setter into the function `<structure N> name=`, and a class
  variable into a variable. A method's first parameter is annotated with the
  class's objects, a class method's with `type[...]` of the class.
- `StructureClass::members` lists each member with its kind; `member` finds one
  in the class or its bases. The body checker reads a class variable, calls a
  getter for a property, calls a method with the object, a class method with the
  class, or the object's class through an object, and writes a class variable or
  a property through its setter.
- `S(arguments)` makes an object, every byte zero, then calls `__init__` with it
  when the class or a base defines one. In a method, `super().__init__(...)`
  without one above it gives the fields their values, and `super().name(...)`
  calls the base's method.
- An object made through a class value is made of the class the value holds,
  when a class of the program derives from it, so a class method called through
  a derived class makes an object of that class.
- `__repr__` and `__str__` fill the slots of the class's type object, which
  `repr`, `str` and `print` call.
- A member a derived class defines again, the other special methods, other
  decorators and a method held as a value are refused under FFI-16, planned for
  1.0. Calls are direct, so until then no class may change what a base's member
  does.

## Consequences

- A structure's methods cost what a module function's call costs, and its
  objects stay as ADR-0048 lays them out.
- Overriding needs dispatch on the object's class, as option 3 gives; FFI-16
  adds it when it accepts members defined again.
- A member of a structure declared in another module is reached through that
  module's names, so the module is checked first, as imports already order
  modules.
- Adding an attribute to a structure object that is no field is refused under
  CLS-62, as it is for any object until 2.0.

## Related requirements

FFI-11, FFI-16, CLS-62, ADR-0048, ADR-0049.
