"""Bisection algorithms."""

from collections.abc import Callable, MutableSequence, Sequence
from typing import overload

# A key function gives values of another type than the items, which the overloads with `key`
# take; each call runs the copy for its overload, which has only that overload's code.


@overload
def insort_right[T](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> None: ...
@overload
def insort_right[T, K](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> None: ...
def insort_right[T, K](
    a: MutableSequence[T],
    x: T,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> None:
    """Insert item x in list a, and keep it sorted assuming a is sorted.

    If x is already in a, insert it to the right of the rightmost x.

    Optional args lo (default 0) and hi (default len(a)) bound the
    slice of a to be searched.

    A custom key function can be supplied to customize the sort order.
    """
    if key is None:
        lo = bisect_right(a, x, lo, hi)
    else:
        lo = bisect_right(a, key(x), lo, hi, key=key)
    a.insert(lo, x)


@overload
def bisect_right[T](
    a: Sequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> int: ...
@overload
def bisect_right[T, K](
    a: Sequence[T], x: K, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> int: ...
def bisect_right[T, K](
    a: Sequence[T],
    x: K,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> int:
    """Return the index where to insert item x in list a, assuming a is sorted.

    The return value i is such that all e in a[:i] have e <= x, and all e in
    a[i:] have e > x.  So if x already appears in the list, a.insert(i, x) will
    insert just after the rightmost x already there.

    Optional args lo (default 0) and hi (default len(a)) bound the
    slice of a to be searched.

    A custom key function can be supplied to customize the sort order.
    """
    # The wording is CPython 3.15's; 3.12 to 3.14 say "lo must be non-negative" (STD-05).
    if lo < 0:
        raise ValueError("lo cannot be negative")
    end = len(a) if hi is None else hi
    if key is None:
        while lo < end:
            mid = (lo + end) // 2
            if x < a[mid]:
                end = mid
            else:
                lo = mid + 1
        return lo
    while lo < end:
        mid = (lo + end) // 2
        if x < key(a[mid]):
            end = mid
        else:
            lo = mid + 1
    return lo


@overload
def insort_left[T](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> None: ...
@overload
def insort_left[T, K](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> None: ...
def insort_left[T, K](
    a: MutableSequence[T],
    x: T,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> None:
    """Insert item x in list a, and keep it sorted assuming a is sorted.

    If x is already in a, insert it to the left of the leftmost x.

    Optional args lo (default 0) and hi (default len(a)) bound the
    slice of a to be searched.

    A custom key function can be supplied to customize the sort order.
    """
    if key is None:
        lo = bisect_left(a, x, lo, hi)
    else:
        lo = bisect_left(a, key(x), lo, hi, key=key)
    a.insert(lo, x)


@overload
def bisect_left[T](
    a: Sequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> int: ...
@overload
def bisect_left[T, K](
    a: Sequence[T], x: K, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> int: ...
def bisect_left[T, K](
    a: Sequence[T],
    x: K,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> int:
    """Return the index where to insert item x in list a, assuming a is sorted.

    The return value i is such that all e in a[:i] have e < x, and all e in
    a[i:] have e >= x.  So if x already appears in the list, a.insert(i, x) will
    insert just before the leftmost x already there.

    Optional args lo (default 0) and hi (default len(a)) bound the
    slice of a to be searched.

    A custom key function can be supplied to customize the sort order.
    """
    if lo < 0:
        raise ValueError("lo cannot be negative")
    end = len(a) if hi is None else hi
    if key is None:
        while lo < end:
            mid = (lo + end) // 2
            if a[mid] < x:
                lo = mid + 1
            else:
                end = mid
        return lo
    while lo < end:
        mid = (lo + end) // 2
        if key(a[mid]) < x:
            lo = mid + 1
        else:
            end = mid
    return lo


@overload
def bisect[T](
    a: Sequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> int: ...
@overload
def bisect[T, K](
    a: Sequence[T], x: K, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> int: ...
def bisect[T, K](
    a: Sequence[T],
    x: K,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> int:
    """Return the index where to insert item x in list a, as bisect_right does."""
    if lo < 0:
        raise ValueError("lo cannot be negative")
    end = len(a) if hi is None else hi
    if key is None:
        while lo < end:
            mid = (lo + end) // 2
            if x < a[mid]:
                end = mid
            else:
                lo = mid + 1
        return lo
    while lo < end:
        mid = (lo + end) // 2
        if x < key(a[mid]):
            end = mid
        else:
            lo = mid + 1
    return lo


@overload
def insort[T](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: None = None
) -> None: ...
@overload
def insort[T, K](
    a: MutableSequence[T], x: T, lo: int = 0, hi: int | None = None, *, key: Callable[[T], K]
) -> None: ...
def insort[T, K](
    a: MutableSequence[T],
    x: T,
    lo: int = 0,
    hi: int | None = None,
    *,
    key: Callable[[T], K] | None = None,
) -> None:
    """Insert item x in list a, and keep it sorted, as insort_right does."""
    if key is None:
        insort_right(a, x, lo, hi)
    else:
        insort_right(a, x, lo, hi, key=key)
