# ADR-0148: Let an override take more parameters with defaults

## Status

Accepted

## Date

2026-11-27

## Context

An override took exactly its base method's parameters (CLS-04). PEP 484
type checkers also accept an override that adds parameters after the
base's when a call through the base can leave them out: each has a
default, or is `*args` or `**kwargs`. CPython's `datetime.isoformat(sep,
timespec)` overrides `date.isoformat()` so, and `datetime.replace` adds
the time fields to `date.replace`. A call through the base's type reaches
the override through the class's method table, which holds functions of
the base's signature.

## Options considered

1. **Keep the count.** `datetime` cannot be written as CPython's.
2. **Reach such an override through an adapter.** The class already
   holds an adapter of the base's signature for an override whose
   parameters or result are held otherwise (CLS-04); the adapter calls
   the override with the base's arguments, and the call gives each
   parameter it leaves out its default, as any call does.

## Decision

Option 2. An override may take parameters after its base's when each
has a default or is `*args` or `**kwargs`; its class's method table
holds an adapter of the base's signature, which passes the base's
arguments and leaves the others to their defaults.

## Consequences

- `datetime` overrides `isoformat` and `replace` as CPython does
  (LIB-35).
- A call through the base costs one call more for such an override.
- An override that adds a parameter between the base's, or a
  keyword-only one before the base's last, is still E0404.

## Related requirements

CLS-52, CLS-04, LIB-35, ADR-0021.
