"""Functional tools for creating and using iterators.

Infinite iterators:
count(start=0, step=1) --> start, start+step, start+2*step, ...
cycle(p) --> p0, p1, ... plast, p0, p1, ...
repeat(elem [,n]) --> elem, elem, elem, ... endlessly or up to n times

Iterators terminating on the shortest input sequence:
accumulate(p[, func]) --> p0, p0+p1, p0+p1+p2
batched(p, n) --> [p0, p1, ..., p_n-1], [p_n, p_n+1, ..., p_2n-1], ...
chain(p, q, ...) --> p0, p1, ... plast, q0, q1, ...
chain.from_iterable([p, q, ...]) --> p0, p1, ... plast, q0, q1, ...
compress(data, selectors) --> (d[0] if s[0]), (d[1] if s[1]), ...
dropwhile(predicate, seq) --> seq[n], seq[n+1], starting when predicate fails
groupby(iterable[, keyfunc]) --> sub-iterators grouped by value of keyfunc(v)
filterfalse(predicate, seq) --> elements of seq where predicate(elem) is False
islice(seq, [start,] stop [, step]) --> elements from
       seq[start:stop:step]
pairwise(s) --> (s[0],s[1]), (s[1],s[2]), (s[2], s[3]), ...
starmap(fun, seq) --> fun(*seq[0]), fun(*seq[1]), ...
tee(it, n=2) --> (it1, it2 , ... itn) splits one iterator into n
takewhile(predicate, seq) --> seq[0], seq[1], until predicate fails
zip_longest(p, q, ...) --> (p[0], q[0]), (p[1], q[1]), ...

Combinatoric generators:
product(p, q, ... [repeat=1]) --> cartesian product
permutations(p[, r])
combinations(p, r)
combinations_with_replacement(p, r)
"""

from collections.abc import Callable, Iterable, Iterator
from typing import Any, Literal, overload

# The classes whose values are of the types their arguments give, such as the rows of
# `product`, hold them as `Any`; each copy converts a value to its own type as it gives it.

class _Missing:
    """The class of the one value no argument gives."""


# A value no argument gives, which `is` tells apart from every other.
_MISSING: Any = _Missing()


class count[N]:
    """Return a count object whose .__next__() method returns consecutive values.

    Equivalent to:
        def count(firstval=0, step=1):
            x = firstval
            while 1:
                yield x
                x += step
    """

    @overload
    def __init__(self: "count[int]") -> None: ...
    @overload
    def __init__(self, start: N) -> None: ...
    @overload
    def __init__(self, start: N, step: N) -> None: ...
    @overload
    def __init__[A, B](self: "count[A | B]", start: A, step: B) -> None: ...
    @overload
    def __init__[B](self: "count[int | B]", *, step: B) -> None: ...
    def __init__(self, start: Any = 0, step: Any = 1) -> None:
        if not _is_number(start) or not _is_number(step):
            raise TypeError("a number is required")
        self._next: Any = start
        self._step: Any = step

    def __iter__(self) -> "count[N]":
        return self

    def __next__(self) -> N:
        value = self._next
        self._next = self._next + self._step
        return value

    def __repr__(self) -> str:
        if type(self._step) is int and self._step == 1:
            return f"count({self._next!r})"
        return f"count({self._next!r}, {self._step!r})"


def _is_number(value: Any) -> bool:
    return isinstance(value, (int, float))


class cycle[T]:
    """Return elements from the iterable until it is exhausted. Then repeat the sequence indefinitely."""

    def __init__(self, iterable: Iterable[T], /) -> None:
        self._source: Iterator[T] = iter(iterable)
        self._saved: list[T] = []
        self._index = 0
        self._first_pass = True

    def __iter__(self) -> "cycle[T]":
        return self

    def __next__(self) -> T:
        if self._first_pass:
            for item in self._source:
                self._saved.append(item)
                return item
            self._first_pass = False
        if not self._saved:
            raise StopIteration
        item = self._saved[self._index]
        self._index = (self._index + 1) % len(self._saved)
        return item


class repeat[T]:
    """repeat(object [,times]) -> create an iterator which returns the object
    for the specified number of times.  If not specified, returns the object
    endlessly.
    """

    @overload
    def __init__(self, object: T) -> None: ...
    @overload
    def __init__(self, object: T, times: int) -> None: ...
    def __init__(self, object: T, times: int | None = None) -> None:
        self._object = object
        self._times = None if times is None else max(times, 0)

    def __iter__(self) -> "repeat[T]":
        return self

    def __next__(self) -> T:
        times = self._times
        if times is None:
            return self._object
        if times == 0:
            raise StopIteration
        self._times = times - 1
        return self._object

    def __repr__(self) -> str:
        if self._times is None:
            return f"repeat({self._object!r})"
        return f"repeat({self._object!r}, {self._times})"


class accumulate[T]:
    """Return series of accumulated sums (or other binary function results)."""

    @overload
    def __init__(
        self, iterable: Iterable[T], func: None = None, *, initial: T | None = None
    ) -> None: ...
    @overload
    def __init__(
        self, iterable: Iterable[T], func: Callable[[T, T], T], *, initial: T | None = None
    ) -> None: ...
    @overload
    def __init__[S](
        self, iterable: Iterable[S], func: Callable[[T, S], T], *, initial: T | None = None
    ) -> None: ...
    def __init__(self, iterable: Any, func: Any = None, *, initial: Any = None) -> None:
        self._source: Any = iter(iterable)
        self._func: Any = func
        self._total: Any = initial
        self._started = initial is not None
        self._initial_given = initial is not None

    def __iter__(self) -> "accumulate[T]":
        return self

    def __next__(self) -> T:
        if self._initial_given:
            self._initial_given = False
            return self._total
        for element in self._source:
            if not self._started:
                self._started = True
                self._total = element
            elif self._func is None:
                self._total = self._total + element
            else:
                func = self._func
                self._total = func(self._total, element)
            return self._total
        raise StopIteration


class batched[T]:
    """Batch data into tuples of length n. The last batch may be shorter than n."""

    @overload
    def __init__[A](
        self: "batched[tuple[A, ...]]", iterable: Iterable[A], n: int, *, strict: bool = False
    ) -> None: ...
    def __init__(self, iterable: Any, n: int, *, strict: bool = False) -> None:
        if n < 1:
            raise ValueError("n must be at least one")
        self._source: Any = iter(iterable)
        self._size = n
        # `strict` is Python 3.13's, which a program passes from that floor (LIB-32).
        self._strict = strict

    def __iter__(self) -> "batched[T]":
        return self

    def __next__(self) -> T:
        batch: list[Any] = []
        for item in self._source:
            batch.append(item)
            if len(batch) == self._size:
                break
        if not batch:
            raise StopIteration
        if self._strict and len(batch) < self._size:
            # The iterator ends with the error, as CPython's does.
            ended: list[Any] = []
            self._source = iter(ended)
            raise ValueError("batched(): incomplete batch")
        made: Any = tuple(batch)
        return made


class chain[T]:
    """Return a chain object whose .__next__() method returns elements from the
    first iterable until it is exhausted, then elements from the next
    iterable, until all of the iterables are exhausted.
    """

    def __init__(self, *iterables: Iterable[T]) -> None:
        self._sources: Iterator[Iterable[T]] = iter(iterables)
        self._active: Iterator[T] | None = None

    @staticmethod
    def from_iterable[S](iterable: Iterable[Iterable[S]], /) -> "chain[S]":
        """Alternative chain() constructor taking a single iterable argument that evaluates lazily."""
        made = chain[S]()
        made._sources = iter(iterable)
        return made

    def __iter__(self) -> "chain[T]":
        return self

    def __next__(self) -> T:
        while True:
            active = self._active
            if active is not None:
                for item in active:
                    return item
            for source in self._sources:
                self._active = iter(source)
                break
            else:
                self._active = None
                raise StopIteration


class compress[T]:
    """Return data elements corresponding to true selector elements."""

    def __init__(self, data: Iterable[T], selectors: Any) -> None:
        self._data: Iterator[T] = iter(data)
        self._selectors: Any = iter(selectors)

    def __iter__(self) -> "compress[T]":
        return self

    def __next__(self) -> T:
        for item in self._data:
            for selector in self._selectors:
                if selector:
                    return item
                break
            else:
                raise StopIteration
        raise StopIteration


class dropwhile[T]:
    """Drop items from the iterable while predicate(item) is true."""

    @overload
    def __init__[R](self, predicate: Callable[[T], R], iterable: Iterable[T], /) -> None: ...
    def __init__(self, predicate: Any, iterable: Iterable[T], /) -> None:
        self._predicate: Any = predicate
        self._source: Iterator[T] = iter(iterable)
        self._dropping = True

    def __iter__(self) -> "dropwhile[T]":
        return self

    def __next__(self) -> T:
        for item in self._source:
            predicate = self._predicate
            if self._dropping and predicate(item):
                continue
            self._dropping = False
            return item
        raise StopIteration


class takewhile[T]:
    """Return successive entries from an iterable as long as the predicate evaluates to true for each entry."""

    @overload
    def __init__[R](self, predicate: Callable[[T], R], iterable: Iterable[T], /) -> None: ...
    def __init__(self, predicate: Any, iterable: Iterable[T], /) -> None:
        self._predicate: Any = predicate
        self._source: Iterator[T] = iter(iterable)
        self._done = False

    def __iter__(self) -> "takewhile[T]":
        return self

    def __next__(self) -> T:
        if not self._done:
            predicate = self._predicate
            for item in self._source:
                if predicate(item):
                    return item
                break
            self._done = True
        raise StopIteration


class filterfalse[T]:
    """Return those items of iterable for which function(item) is false.

    If function is None, return the items that are false.
    """

    @overload
    def __init__(self, function: None, iterable: Iterable[T], /) -> None: ...
    @overload
    def __init__[R](self, function: Callable[[T], R], iterable: Iterable[T], /) -> None: ...
    def __init__(self, function: Any, iterable: Iterable[T], /) -> None:
        self._function: Any = function
        self._source: Iterator[T] = iter(iterable)

    def __iter__(self) -> "filterfalse[T]":
        return self

    def __next__(self) -> T:
        for item in self._source:
            held: Any = item
            if self._function is None:
                if not held:
                    return item
            else:
                function = self._function
                if not function(item):
                    return item
        raise StopIteration


class _grouper[K, V]:
    """The values of one group of a groupby, read until the groupby moves on."""

    def __init__(self, parent: "groupby[K, V]", target: Any) -> None:
        self._parent = parent
        self._target: Any = target
        # The groupby holds the token of its current group, not the group, so the two make no
        # cycle of references.
        self._token = parent._token

    def __iter__(self) -> "_grouper[K, V]":
        return self

    def __next__(self) -> V:
        parent = self._parent
        if parent._token is not self._token:
            raise StopIteration
        if parent._current is _MISSING:
            parent._step()
        if not _same(self._target, parent._current_key):
            raise StopIteration
        value: Any = parent._current
        parent._current = _MISSING
        return value


class groupby[K, V]:
    """make an iterator that returns consecutive keys and groups from the iterable

      iterable
        Elements to divide into groups according to the key function.
      key
        A function for computing the group category for each element.
        If the key function is not specified or is None, the element itself
        is used for grouping.
    """

    _token: _Missing

    @overload
    def __init__[A](self: "groupby[A, A]", iterable: Iterable[A], key: None = None) -> None: ...
    @overload
    def __init__[A, B](
        self: "groupby[B, A]", iterable: Iterable[A], key: Callable[[A], B]
    ) -> None: ...
    def __init__(self, iterable: Any, key: Any = None) -> None:
        self._key: Any = key
        self._source: Any = iter(iterable)
        self._target: Any = _MISSING
        self._current_key: Any = _MISSING
        self._current: Any = _MISSING
        self._token = _Missing()

    def __iter__(self) -> "groupby[K, V]":
        return self

    def __next__(self) -> tuple[K, _grouper[K, V]]:
        self._token = _Missing()
        # Skip what is left of the group before.
        while True:
            if self._current_key is _MISSING:
                pass
            elif self._target is _MISSING or not _same(self._target, self._current_key):
                break
            self._step()
        self._target = self._current_key
        grouper = _grouper[K, V](self, self._target)
        key: Any = self._current_key
        return key, grouper

    def _step(self) -> None:
        value = next(self._source)
        key = self._key
        self._current_key = value if key is None else key(value)
        self._current = value


def _same(first: Any, second: Any) -> bool:
    """Returns whether two keys are one group's: the same object, or equal ones."""
    return first is second or bool(first == second)


class islice[T]:
    """islice(iterable, stop) --> islice object
    islice(iterable, start, stop[, step]) --> islice object

    Return an iterator whose next() method returns selected values from an
    iterable.  If start is specified, will skip all preceding elements;
    otherwise, start defaults to zero.  Step defaults to one.  If
    specified as another value, step determines how many values are
    skipped between successive calls.  Works like a slice() on a list
    but returns an iterator.
    """

    @overload
    def __init__(self, iterable: Iterable[T], stop: int | None, /) -> None: ...
    @overload
    def __init__(self, iterable: Iterable[T], start: int | None, stop: int | None, /) -> None: ...
    @overload
    def __init__(
        self, iterable: Iterable[T], start: int | None, stop: int | None, step: int | None, /
    ) -> None: ...
    def __init__(self, iterable: Iterable[T], *bounds: int | None) -> None:
        start: int | None = 0
        step: int | None = 1
        if len(bounds) == 1:
            stop = bounds[0]
        else:
            start, stop = bounds[0], bounds[1]
            if len(bounds) == 3:
                step = bounds[2]
        if stop is not None and stop < 0:
            raise ValueError(
                "Stop argument for islice() must be None or an integer: 0 <= x <= sys.maxsize."
            )
        first = 0 if start is None else start
        if first < 0:
            raise ValueError(
                "Indices for islice() must be None or an integer: 0 <= x <= sys.maxsize."
            )
        stride = 1 if step is None else step
        if stride < 1:
            raise ValueError("Step for islice() must be a positive integer or None.")
        self._source: Iterator[T] | None = iter(iterable)
        self._next = first
        self._stop: int | None = stop
        self._step = stride
        self._count = 0

    def __iter__(self) -> "islice[T]":
        return self

    def __next__(self) -> T:
        source = self._source
        if source is None:
            raise StopIteration
        stop = self._stop
        if stop is not None and self._count >= stop:
            return self._empty()
        # The items before the next one taken are read and dropped, as CPython reads them.
        while self._count < self._next:
            for _ in source:
                break
            else:
                return self._empty()
            self._count += 1
        if stop is not None and self._count >= stop:
            return self._empty()
        for item in source:
            self._count += 1
            self._next += self._step
            if stop is not None and self._next > stop:
                self._next = stop
            return item
        return self._empty()

    def _empty(self) -> T:
        self._source = None
        raise StopIteration


class starmap[T]:
    """Return an iterator whose values are returned from the function evaluated with an argument tuple taken from the given sequence."""

    @overload
    def __init__[A](self, function: Callable[[A], T], iterable: Iterable[tuple[A]], /) -> None: ...
    @overload
    def __init__[A, B](
        self, function: Callable[[A, B], T], iterable: Iterable[tuple[A, B]], /
    ) -> None: ...
    @overload
    def __init__[A, B, C](
        self, function: Callable[[A, B, C], T], iterable: Iterable[tuple[A, B, C]], /
    ) -> None: ...
    def __init__(self, function: Any, iterable: Any, /) -> None:
        self._function: Any = function
        self._source: Any = iter(iterable)

    def __iter__(self) -> "starmap[T]":
        return self

    def __next__(self) -> T:
        function = self._function
        for arguments in self._source:
            values: list[Any] = list(arguments)
            if len(values) == 1:
                return function(values[0])
            if len(values) == 2:
                return function(values[0], values[1])
            return function(values[0], values[1], values[2])
        raise StopIteration


class _tee[T]:
    """Iterator wrapped to make it copyable."""

    def __init__(self, source: Iterator[T], link: "_Link[T]") -> None:
        self._source = source
        self._link = link

    def __iter__(self) -> "_tee[T]":
        return self

    def __next__(self) -> T:
        link = self._link
        following = link.following
        if following is None:
            value = next(self._source)
            following = _Link[T]()
            link.value = value
            link.following = following
            self._link = following
            return value
        self._link = following
        value: Any = link.value
        return value


class _Link[T]:
    """One value of a tee'd iterator and the link after it, shared by every copy."""

    def __init__(self) -> None:
        self.value: T | None = None
        self.following: _Link[T] | None = None


def tee[T](iterable: Iterable[T], n: int = 2, /) -> tuple[_tee[T], ...]:
    """Returns a tuple of n independent iterators."""
    if n < 0:
        raise ValueError("n must be >= 0")
    source = iter(iterable)
    link = _Link[T]()
    return tuple(_tee(source, link) for _ in range(n))


class pairwise[T]:
    """Return an iterator of overlapping pairs taken from the input iterator.

        s -> (s0,s1), (s1,s2), (s2, s3), ...
    """

    @overload
    def __init__[A](self: "pairwise[tuple[A, A]]", iterable: Iterable[A], /) -> None: ...
    def __init__(self, iterable: Any, /) -> None:
        self._source: Any = iter(iterable)
        self._last: Any = _MISSING
        self._done = False

    def __iter__(self) -> "pairwise[T]":
        return self

    def __next__(self) -> T:
        if self._done:
            raise StopIteration
        try:
            if self._last is _MISSING:
                self._last = next(self._source)
            value = next(self._source)
        except StopIteration:
            self._done = True
            raise
        pair: Any = (self._last, value)
        self._last = value
        return pair


class zip_longest[T]:
    """Return a zip_longest object whose .__next__() method returns a tuple where
    the i-th element comes from the i-th iterable argument.  The .__next__()
    method continues until the longest iterable in the argument sequence
    is exhausted and then it raises StopIteration.  When the shorter iterables
    are exhausted, the fillvalue is substituted in their place.  The fillvalue
    defaults to None or can be specified by a keyword argument.
    """

    @overload
    def __init__[A](
        self: "zip_longest[tuple[A]]", iter1: Iterable[A], /, *, fillvalue: object = None
    ) -> None: ...
    @overload
    def __init__[A, B](
        self: "zip_longest[tuple[A | None, B | None]]", iter1: Iterable[A], iter2: Iterable[B], /
    ) -> None: ...
    @overload
    def __init__[A, B, F](
        self: "zip_longest[tuple[A | F, B | F]]",
        iter1: Iterable[A],
        iter2: Iterable[B],
        /,
        *,
        fillvalue: F,
    ) -> None: ...
    @overload
    def __init__[A, B, C](
        self: "zip_longest[tuple[A | None, B | None, C | None]]",
        iter1: Iterable[A],
        iter2: Iterable[B],
        iter3: Iterable[C],
        /,
    ) -> None: ...
    @overload
    def __init__[A, B, C, F](
        self: "zip_longest[tuple[A | F, B | F, C | F]]",
        iter1: Iterable[A],
        iter2: Iterable[B],
        iter3: Iterable[C],
        /,
        *,
        fillvalue: F,
    ) -> None: ...
    @overload
    def __init__[A](
        self: "zip_longest[tuple[A | None, ...]]", *iterables: Iterable[A]
    ) -> None: ...
    @overload
    def __init__[A, F](
        self: "zip_longest[tuple[A | F, ...]]", *iterables: Iterable[A], fillvalue: F
    ) -> None: ...
    def __init__(self, *iterables: Any, fillvalue: Any = None) -> None:
        self._sources: list[Any] = [iter(iterable) for iterable in iterables]
        self._active = len(self._sources)
        self._fill: Any = fillvalue

    def __iter__(self) -> "zip_longest[T]":
        return self

    def __next__(self) -> T:
        if self._active == 0:
            raise StopIteration
        row: list[Any] = []
        for index, source in enumerate(self._sources):
            if source is _MISSING:
                row.append(self._fill)
                continue
            for item in source:
                row.append(item)
                break
            else:
                self._active -= 1
                if self._active == 0:
                    raise StopIteration
                self._sources[index] = _MISSING
                row.append(self._fill)
        made: Any = tuple(row)
        return made


class product[T]:
    """Cartesian product of input iterables.  Equivalent to nested for-loops.

    For example, product(A, B) returns the same as:  ((x,y) for x in A for y in B).
    The leftmost iterators are in the outermost for-loop, so the output tuples
    cycle in a manner similar to an odometer (with the rightmost element changing
    on every iteration).

    To compute the product of an iterable with itself, specify the number
    of repetitions with the optional repeat keyword argument. For example,
    product(A, repeat=4) means the same as product(A, A, A, A).

    product('ab', range(3)) --> ('a',0) ('a',1) ('a',2) ('b',0) ('b',1) ('b',2)
    product((0,1), (0,1), (0,1)) --> (0,0,0) (0,0,1) (0,1,0) (0,1,1) (1,0,0) ...
    """

    @overload
    def __init__[A](self: "product[tuple[A]]", iter1: Iterable[A], /) -> None: ...
    @overload
    def __init__[A, B](
        self: "product[tuple[A, B]]", iter1: Iterable[A], iter2: Iterable[B], /
    ) -> None: ...
    @overload
    def __init__[A, B, C](
        self: "product[tuple[A, B, C]]",
        iter1: Iterable[A],
        iter2: Iterable[B],
        iter3: Iterable[C],
        /,
    ) -> None: ...
    @overload
    def __init__[A, B, C, D](
        self: "product[tuple[A, B, C, D]]",
        iter1: Iterable[A],
        iter2: Iterable[B],
        iter3: Iterable[C],
        iter4: Iterable[D],
        /,
    ) -> None: ...
    @overload
    def __init__[A](
        self: "product[tuple[A, ...]]", *iterables: Iterable[A], repeat: int = 1
    ) -> None: ...
    def __init__(self, *iterables: Any, repeat: int = 1) -> None:
        if repeat < 0:
            raise ValueError("repeat argument cannot be negative")
        pools: list[list[Any]] = [list(pool) for pool in iterables]
        self._pools: list[list[Any]] = pools * repeat
        self._indices: list[int] = []
        self._started = False
        self._done = False

    def __iter__(self) -> "product[T]":
        return self

    def __next__(self) -> T:
        if self._done:
            raise StopIteration
        pools = self._pools
        indices = self._indices
        if not self._started:
            self._started = True
            if any(len(pool) == 0 for pool in pools):
                self._done = True
                raise StopIteration
            self._indices = [0] * len(pools)
            return self._row()
        i = len(pools) - 1
        while i >= 0:
            indices[i] += 1
            if indices[i] < len(pools[i]):
                return self._row()
            indices[i] = 0
            i -= 1
        self._done = True
        raise StopIteration

    def _row(self) -> T:
        indices = self._indices
        made: Any = tuple(self._pools[i][indices[i]] for i in range(len(indices)))
        return made


class permutations[T]:
    """Return successive r-length permutations of elements in the iterable.

    permutations(range(3), 2) --> (0,1), (0,2), (1,0), (1,2), (2,0), (2,1)
    """

    @overload
    def __init__[A](
        self: "permutations[tuple[A, A]]", iterable: Iterable[A], r: Literal[2]
    ) -> None: ...
    @overload
    def __init__[A](
        self: "permutations[tuple[A, A, A]]", iterable: Iterable[A], r: Literal[3]
    ) -> None: ...
    @overload
    def __init__[A](
        self: "permutations[tuple[A, ...]]", iterable: Iterable[A], r: int | None = None
    ) -> None: ...
    def __init__(self, iterable: Any, r: int | None = None) -> None:
        self._pool: list[Any] = [item for item in iterable]
        n = len(self._pool)
        size = n if r is None else r
        if size < 0:
            raise ValueError("r must be non-negative")
        self._size = size
        self._indices = list(range(n))
        self._cycles = list(range(n, n - size, -1))
        self._started = False
        self._done = size > n

    def __iter__(self) -> "permutations[T]":
        return self

    def __next__(self) -> T:
        if self._done:
            raise StopIteration
        if not self._started:
            self._started = True
            return self._row()
        n = len(self._pool)
        indices = self._indices
        cycles = self._cycles
        i = self._size - 1
        while i >= 0:
            cycles[i] -= 1
            if cycles[i] == 0:
                moved = indices[i]
                del indices[i]
                indices.append(moved)
                cycles[i] = n - i
            else:
                j = cycles[i]
                indices[i], indices[n - j] = indices[n - j], indices[i]
                return self._row()
            i -= 1
        self._done = True
        raise StopIteration

    def _row(self) -> T:
        made: Any = tuple(self._pool[i] for i in self._indices[: self._size])
        return made


class combinations[T]:
    """Return successive r-length combinations of elements in the iterable.

    combinations(range(4), 3) --> (0,1,2), (0,1,3), (0,2,3), (1,2,3)
    """

    @overload
    def __init__[A](
        self: "combinations[tuple[A, A]]", iterable: Iterable[A], r: Literal[2]
    ) -> None: ...
    @overload
    def __init__[A](
        self: "combinations[tuple[A, A, A]]", iterable: Iterable[A], r: Literal[3]
    ) -> None: ...
    @overload
    def __init__[A](
        self: "combinations[tuple[A, ...]]", iterable: Iterable[A], r: int
    ) -> None: ...
    def __init__(self, iterable: Any, r: int) -> None:
        if r < 0:
            raise ValueError("r must be non-negative")
        self._pool: list[Any] = [item for item in iterable]
        self._size = r
        self._indices = list(range(r))
        self._started = False
        self._done = r > len(self._pool)

    def __iter__(self) -> "combinations[T]":
        return self

    def __next__(self) -> T:
        if self._done:
            raise StopIteration
        if not self._started:
            self._started = True
            return self._row()
        n = len(self._pool)
        r = self._size
        indices = self._indices
        i = r - 1
        while i >= 0 and indices[i] == i + n - r:
            i -= 1
        if i < 0:
            self._done = True
            raise StopIteration
        indices[i] += 1
        for j in range(i + 1, r):
            indices[j] = indices[j - 1] + 1
        return self._row()

    def _row(self) -> T:
        made: Any = tuple(self._pool[i] for i in self._indices)
        return made


class combinations_with_replacement[T]:
    """Return successive r-length combinations of elements in the iterable allowing individual elements to have successive repeats.

    combinations_with_replacement('ABC', 2) --> ('A','A'), ('A','B'), ('A','C'), ('B','B'), ('B','C'), ('C','C')
    """

    @overload
    def __init__[A](
        self: "combinations_with_replacement[tuple[A, A]]", iterable: Iterable[A], r: Literal[2]
    ) -> None: ...
    @overload
    def __init__[A](
        self: "combinations_with_replacement[tuple[A, A, A]]",
        iterable: Iterable[A],
        r: Literal[3],
    ) -> None: ...
    @overload
    def __init__[A](
        self: "combinations_with_replacement[tuple[A, ...]]", iterable: Iterable[A], r: int
    ) -> None: ...
    def __init__(self, iterable: Any, r: int) -> None:
        if r < 0:
            raise ValueError("r must be non-negative")
        self._pool: list[Any] = [item for item in iterable]
        self._size = r
        self._indices = [0] * r
        self._started = False
        self._done = len(self._pool) == 0 and r > 0

    def __iter__(self) -> "combinations_with_replacement[T]":
        return self

    def __next__(self) -> T:
        if self._done:
            raise StopIteration
        if not self._started:
            self._started = True
            return self._row()
        n = len(self._pool)
        r = self._size
        indices = self._indices
        i = r - 1
        while i >= 0 and indices[i] == n - 1:
            i -= 1
        if i < 0:
            self._done = True
            raise StopIteration
        value = indices[i] + 1
        for j in range(i, r):
            indices[j] = value
        return self._row()

    def _row(self) -> T:
        made: Any = tuple(self._pool[i] for i in self._indices)
        return made
