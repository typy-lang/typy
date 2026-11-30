"""Heap queue algorithm (a.k.a. priority queue).

Heaps are arrays for which a[k] <= a[2*k+1] and a[k] <= a[2*k+2] for
all k, counting elements from 0.  For the sake of comparison,
non-existing elements are considered to be infinite.  The interesting
property of a heap is that a[0] is always its smallest element.

Usage:

heap = []            # creates an empty heap
heappush(heap, item) # pushes a new item on the heap
item = heappop(heap) # pops the smallest item from the heap
item = heap[0]       # smallest item on the heap without popping it
heapify(x)           # transforms list into a heap, in-place, in linear time
item = heappushpop(heap, item) # pushes a new item and then returns
                               # the smallest item; the heap size is unchanged
item = heapreplace(heap, item) # pops and returns smallest item, and adds
                               # new item; the heap size is unchanged
"""

from collections.abc import Callable, Iterable, Iterator
from typing import overload

__all__ = [
    "heappush",
    "heappop",
    "heapify",
    "heapreplace",
    "heappushpop",
    "heappush_max",
    "heappop_max",
    "heapify_max",
    "heapreplace_max",
    "heappushpop_max",
    "nlargest",
    "nsmallest",
    "merge",
]


def heappush[T](heap: list[T], item: T, /) -> None:
    """Push item onto heap, maintaining the heap invariant."""
    heap.append(item)
    _siftdown(heap, 0, len(heap) - 1)


def heappop[T](heap: list[T], /) -> T:
    """Pop the smallest item off the heap, maintaining the heap invariant."""
    if not heap:
        raise IndexError("index out of range")
    lastelt = heap.pop()
    if heap:
        returnitem = heap[0]
        heap[0] = lastelt
        _siftup(heap, 0)
        return returnitem
    return lastelt


def heapreplace[T](heap: list[T], item: T, /) -> T:
    """Pop and return the current smallest value, and add the new item."""
    if not heap:
        raise IndexError("index out of range")
    returnitem = heap[0]
    heap[0] = item
    _siftup(heap, 0)
    return returnitem


def heappushpop[T](heap: list[T], item: T, /) -> T:
    """Fast version of a heappush followed by a heappop."""
    if len(heap) > 0 and heap[0] < item:
        item, heap[0] = heap[0], item
        _siftup(heap, 0)
    return item


def heapify[T](heap: list[T], /) -> None:
    """Transform list into a heap, in-place, in O(len(x)) time."""
    n = len(heap)
    for i in reversed(range(n // 2)):
        _siftup(heap, i)


# The max-heap functions are Python 3.14's, which a program reads from that floor (LIB-32).


def heappush_max[T](heap: list[T], item: T, /) -> None:
    """Push item onto max heap, maintaining the heap invariant."""
    heap.append(item)
    _siftdown_max(heap, 0, len(heap) - 1)


def heappop_max[T](heap: list[T], /) -> T:
    """Maxheap variant of heappop."""
    if not heap:
        raise IndexError("index out of range")
    lastelt = heap.pop()
    if heap:
        returnitem = heap[0]
        heap[0] = lastelt
        _siftup_max(heap, 0)
        return returnitem
    return lastelt


def heapreplace_max[T](heap: list[T], item: T, /) -> T:
    """Maxheap variant of heapreplace."""
    if not heap:
        raise IndexError("index out of range")
    returnitem = heap[0]
    heap[0] = item
    _siftup_max(heap, 0)
    return returnitem


def heappushpop_max[T](heap: list[T], item: T, /) -> T:
    """Maxheap variant of heappushpop.

    The combined action runs more efficiently than heappush_max()
    followed by a separate call to heappop_max()."""
    if len(heap) > 0 and item < heap[0]:
        item, heap[0] = heap[0], item
        _siftup_max(heap, 0)
    return item


def heapify_max[T](heap: list[T], /) -> None:
    """Maxheap variant of heapify."""
    n = len(heap)
    for i in reversed(range(n // 2)):
        _siftup_max(heap, i)


def _siftdown[T](heap: list[T], startpos: int, pos: int) -> None:
    newitem = heap[pos]
    while pos > startpos:
        parentpos = (pos - 1) >> 1
        parent = heap[parentpos]
        if newitem < parent:
            heap[pos] = parent
            pos = parentpos
            continue
        break
    heap[pos] = newitem


def _siftup[T](heap: list[T], pos: int) -> None:
    endpos = len(heap)
    startpos = pos
    newitem = heap[pos]
    childpos = 2 * pos + 1
    while childpos < endpos:
        rightpos = childpos + 1
        if rightpos < endpos and not heap[childpos] < heap[rightpos]:
            childpos = rightpos
        heap[pos] = heap[childpos]
        pos = childpos
        childpos = 2 * pos + 1
    heap[pos] = newitem
    _siftdown(heap, startpos, pos)


def _siftdown_max[T](heap: list[T], startpos: int, pos: int) -> None:
    newitem = heap[pos]
    while pos > startpos:
        parentpos = (pos - 1) >> 1
        parent = heap[parentpos]
        if parent < newitem:
            heap[pos] = parent
            pos = parentpos
            continue
        break
    heap[pos] = newitem


def _siftup_max[T](heap: list[T], pos: int) -> None:
    endpos = len(heap)
    startpos = pos
    newitem = heap[pos]
    childpos = 2 * pos + 1
    while childpos < endpos:
        rightpos = childpos + 1
        if rightpos < endpos and not heap[rightpos] < heap[childpos]:
            childpos = rightpos
        heap[pos] = heap[childpos]
        pos = childpos
        childpos = 2 * pos + 1
    heap[pos] = newitem
    _siftdown_max(heap, startpos, pos)


@overload
def merge[T](*iterables: Iterable[T], key: None = None, reverse: bool = False) -> Iterator[T]: ...
@overload
def merge[T, K](
    *iterables: Iterable[T], key: Callable[[T], K], reverse: bool = False
) -> Iterator[T]: ...
def merge[T, K](
    *iterables: Iterable[T], key: Callable[[T], K] | None = None, reverse: bool = False
) -> Iterator[T]:
    """Merge multiple sorted inputs into a single sorted output.

    Similar to sorted(itertools.chain(*iterables)) but returns a generator,
    does not pull the data into memory all at once, and assumes that each of
    the input streams is already sorted (smallest to largest).

    If *key* is not None, applies a key function to each element to determine
    its sort order.

    If *reverse* is True, the input streams are assumed to be sorted from
    largest to smallest and the result is sorted the same way.
    """
    sources: dict[int, Iterator[T]] = {}
    direction = -1 if reverse else 1
    if key is None:
        heap: list[tuple[T, int]] = []
        for order, iterable in enumerate(iterables):
            source = iter(iterable)
            for value in source:
                heap.append((value, order * direction))
                sources[order * direction] = source
                break
        if reverse:
            heapify_max(heap)
        else:
            heapify(heap)
        while len(heap) > 1:
            value, order = heap[0]
            yield value
            advanced = False
            for following in sources[order]:
                if reverse:
                    heapreplace_max(heap, (following, order))
                else:
                    heapreplace(heap, (following, order))
                advanced = True
                break
            if not advanced:
                if reverse:
                    heappop_max(heap)
                else:
                    heappop(heap)
        if heap:
            value, order = heap[0]
            yield value
            yield from sources[order]
        return
    # The heap holds each source's key and order, which differ between sources, so the items,
    # held by order, are never compared.
    keyed: list[tuple[K, int]] = []
    values: dict[int, T] = {}
    for order, iterable in enumerate(iterables):
        source = iter(iterable)
        for value in source:
            keyed.append((key(value), order * direction))
            values[order * direction] = value
            sources[order * direction] = source
            break
    if reverse:
        heapify_max(keyed)
    else:
        heapify(keyed)
    while len(keyed) > 1:
        _, order = keyed[0]
        yield values[order]
        advanced = False
        for following in sources[order]:
            values[order] = following
            if reverse:
                heapreplace_max(keyed, (key(following), order))
            else:
                heapreplace(keyed, (key(following), order))
            advanced = True
            break
        if not advanced:
            if reverse:
                heappop_max(keyed)
            else:
                heappop(keyed)
    if keyed:
        _, order = keyed[0]
        yield values[order]
        yield from sources[order]


@overload
def nsmallest[T](n: int, iterable: Iterable[T], key: None = None) -> list[T]: ...
@overload
def nsmallest[T, K](n: int, iterable: Iterable[T], key: Callable[[T], K]) -> list[T]: ...
def nsmallest[T, K](
    n: int, iterable: Iterable[T], key: Callable[[T], K] | None = None
) -> list[T]:
    """Find the n smallest elements in a dataset.

    Equivalent to:  sorted(iterable, key=key)[:n]
    """
    source = iter(iterable)
    if key is None:
        result = [(elem, i) for i, elem in zip(range(n), source)]
        if not result:
            return []
        heapify_max(result)
        top = result[0][0]
        order = n
        for elem in source:
            if elem < top:
                heapreplace_max(result, (elem, order))
                top = result[0][0]
                order += 1
        result.sort()
        return [elem for (elem, order) in result]
    # The heap holds each item's key and order, which differ between items, so the items,
    # held by order, are never compared.
    values: dict[int, T] = {}
    keyed: list[tuple[K, int]] = []
    for i, elem in zip(range(n), source):
        keyed.append((key(elem), i))
        values[i] = elem
    if not keyed:
        return []
    heapify_max(keyed)
    top_key = keyed[0][0]
    order = n
    for elem in source:
        found = key(elem)
        if found < top_key:
            del values[keyed[0][1]]
            heapreplace_max(keyed, (found, order))
            values[order] = elem
            top_key = keyed[0][0]
            order += 1
    keyed.sort()
    return [values[order] for (_, order) in keyed]


@overload
def nlargest[T](n: int, iterable: Iterable[T], key: None = None) -> list[T]: ...
@overload
def nlargest[T, K](n: int, iterable: Iterable[T], key: Callable[[T], K]) -> list[T]: ...
def nlargest[T, K](
    n: int, iterable: Iterable[T], key: Callable[[T], K] | None = None
) -> list[T]:
    """Find the n largest elements in a dataset.

    Equivalent to:  sorted(iterable, key=key, reverse=True)[:n]
    """
    source = iter(iterable)
    if key is None:
        result = [(elem, i) for i, elem in zip(range(0, -n, -1), source)]
        if not result:
            return []
        heapify(result)
        top = result[0][0]
        order = -n
        for elem in source:
            if top < elem:
                heapreplace(result, (elem, order))
                top = result[0][0]
                order -= 1
        result.sort(reverse=True)
        return [elem for (elem, order) in result]
    values: dict[int, T] = {}
    keyed: list[tuple[K, int]] = []
    for i, elem in zip(range(0, -n, -1), source):
        keyed.append((key(elem), i))
        values[i] = elem
    if not keyed:
        return []
    heapify(keyed)
    top_key = keyed[0][0]
    order = -n
    for elem in source:
        found = key(elem)
        if top_key < found:
            del values[keyed[0][1]]
            heapreplace(keyed, (found, order))
            values[order] = elem
            top_key = keyed[0][0]
            order -= 1
    keyed.sort(reverse=True)
    return [values[order] for (_, order) in keyed]
