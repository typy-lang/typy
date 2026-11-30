"""Generic (shallow and deep) copying operations.

Interface summary:

        import copy

        x = copy.copy(y)                # make a shallow copy of y
        x = copy.deepcopy(y)            # make a deep copy of y

For module specific errors, copy.Error is raised.

The difference between shallow and deep copying is only relevant for
compound objects (objects that contain other objects, like lists or
class instances).

- A shallow copy constructs a new compound object and then (to the
  extent possible) inserts *the same objects* into it that the
  original contains.

- A deep copy constructs a new compound object and then, recursively,
  inserts *copies* into it of the objects found in the original.

A deep copy keeps a table of the objects already copied during the
current copying pass, so a recursive object is copied once, and a
class may define __copy__() and __deepcopy__() to copy its instances
its own way.

This version does not copy types like module, class, function, method,
nor stack trace, stack frame, nor file, socket, window, nor any
similar types.

The runtime copies each value by its layout, in the order of CPython's
copy: an atomic value is its own copy, a list, a dict, a set and a
bytearray copy themselves, and any other object is made again of its
class without __init__ (LIB-33, ADR-0152).
"""

from typing import Any

import _typy

__all__ = ["Error", "copy", "deepcopy"]


class Error(Exception):
    pass


error = Error  # backward compatibility


def copy[T](x: T) -> T:
    """Shallow copy operation on arbitrary Python objects.

    See the module's __doc__ string for more info.
    """
    return _typy.copy(x)


def deepcopy[T](x: T, memo: dict[int, Any] | None = None) -> T:
    """Deep copy operation on arbitrary Python objects.

    See the module's __doc__ string for more info.
    """
    return _typy.deepcopy(x, memo)
