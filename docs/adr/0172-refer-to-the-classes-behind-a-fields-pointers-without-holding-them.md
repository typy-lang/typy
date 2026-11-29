# ADR-0172: Refer to the classes behind a field's pointers without holding them

## Status

Accepted

## Date

2026-11-29

## Context

The checker keeps each `ctypes.Structure` and `ctypes.Union` subclass as a
`StructureClass` behind an `Arc`, and its layout in a `OnceLock` that every
copy of the class shares (ADR-0049). The layout holds the fields, and a
field holds its class as a `CData`. A linked list names its own class in
its `_fields_`:

```python
class Node(ctypes.Structure):
    pass

Node._fields_ = [("value", ctypes.c_int), ("next", ctypes.POINTER(Node))]
```

The field `next` then holds `Node`, which holds its layout, which holds
`next`: a cycle of reference counts that is never freed. The fuzz target
`stages` found it as a leak, since LeakSanitizer reports the memory left
when the checker is done. A compiler that checks one program and exits
loses nothing, but a process that checks many programs, such as the fuzz
target or an editor's language server, grows with each one.

Two classes can make the same cycle between them, each pointing to the
other, and a function pointer's prototype can name a class too.

## Options considered

1. **Refer to the classes behind a pointer without holding them.** A field
   keeps a copy of each class it reaches through a pointer or a prototype
   that refers to the layout through a `Weak` reference, and the program
   holds every class by its number for as long as it lives.
2. **Keep every layout in a table of the program, by the class's number.**
   No class would hold another, but each of the 85 places that read a
   class's fields would need the table.
3. **Break the cycles when the program is dropped,** clearing each layout.
   A `OnceLock` cannot be cleared through a shared reference, and a class
   still in use elsewhere would lose its fields.

## Decision

Option 1.

- `StructureClass` keeps its layout's cell twice: `laid_out`, which holds
  it, and `layout_cell`, a `Weak` reference to it. A class held by value,
  in a field or an array, is held as before.
- `StructureField::new` replaces each class behind a pointer or in a
  prototype with a copy whose `laid_out` is `None`. The field's class is
  private, and `StructureField::class` returns it with each such copy
  holding its layout again, so no code outside `ctypes::structure` sees a
  copy without its layout.
- `TypedProgram::foreign_structures` holds every class of the program until
  the program is dropped, after lowering, so the `Weak` reference of a
  field always reaches its layout. A class freed while a field still
  points to it is a defect of the compiler, and the program panics there.

## Consequences

- A class that points to itself, or two classes that point to each other,
  are freed with the program, and the fuzz target runs without a leak.
- Each read of a field's class copies the `CData`, and a class behind a
  pointer is copied with its members, a cost of the checker and the
  lowering and none of the compiled program.
- A class held by value makes no cycle: the checker refuses, with E0430, a
  field that holds by value a class whose `_fields_` are not assigned yet,
  so only pointers and prototypes name a class before its layout is
  fixed.

## Related requirements

FFI-03, FFI-06, FFI-11, ADR-0049.
