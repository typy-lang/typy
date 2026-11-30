"""This module implements specialized container datatypes providing
alternatives to Python's general purpose built-in containers, dict,
list, set, and tuple.

* deque        list-like container with fast appends and pops on either end
* defaultdict  dict subclass that calls a factory function to supply missing values
* Counter      dict subclass for counting hashable objects
* OrderedDict  dict subclass that remembers the order entries were added
"""

from collections.abc import Callable, Iterable, Iterator, Mapping
from typing import Any, overload


class deque[T]:
    """A list-like sequence optimized for data accesses near its endpoints."""

    # The items from the left end are `_left` read backwards, then `_right`, so both ends
    # append and pop in constant time without a slot that holds no item.
    _left: list[T]
    _right: list[T]
    _maxlen: int | None
    # Each change of the items counts here, so an iterator finds the deque changed under it.
    _changes: int

    @overload
    def __init__(self, *, maxlen: int | None = None) -> None: ...
    @overload
    def __init__(self, iterable: Iterable[T], maxlen: int | None = None) -> None: ...
    def __init__(self, iterable: Iterable[T] | None = None, maxlen: int | None = None) -> None:
        if maxlen is not None and maxlen < 0:
            raise ValueError("maxlen must be non-negative")
        self._left = []
        self._right = []
        self._maxlen = maxlen
        self._changes = 0
        if iterable is not None:
            self.extend(iterable)

    @property
    def maxlen(self) -> int | None:
        """Maximum size of a deque or None if unbounded."""
        return self._maxlen

    def __len__(self) -> int:
        return len(self._left) + len(self._right)

    def _full(self) -> bool:
        return self._maxlen is not None and len(self) >= self._maxlen

    def append(self, x: T, /) -> None:
        """Add an element to the right side of the deque."""
        self._changes += 1
        if self._maxlen == 0:
            return
        if self._full():
            self._pop_left()
        self._right.append(x)

    def appendleft(self, x: T, /) -> None:
        """Add an element to the left side of the deque."""
        self._changes += 1
        if self._maxlen == 0:
            return
        if self._full():
            self._pop_right()
        self._left.append(x)

    def _pop_left(self) -> T:
        if not self._left:
            half = (len(self._right) + 1) // 2
            self._left = self._right[:half]
            self._left.reverse()
            self._right = self._right[half:]
        return self._left.pop()

    def _pop_right(self) -> T:
        if not self._right:
            half = (len(self._left) + 1) // 2
            self._right = self._left[:half]
            self._right.reverse()
            self._left = self._left[half:]
        return self._right.pop()

    def pop(self) -> T:
        """Remove and return the rightmost element."""
        if not self:
            raise IndexError("pop from an empty deque")
        self._changes += 1
        return self._pop_right()

    def popleft(self) -> T:
        """Remove and return the leftmost element."""
        if not self:
            raise IndexError("pop from an empty deque")
        self._changes += 1
        return self._pop_left()

    def extend(self, iterable: Iterable[T], /) -> None:
        """Extend the right side of the deque with elements from the iterable."""
        items = list(iterable)
        for item in items:
            self.append(item)

    def extendleft(self, iterable: Iterable[T], /) -> None:
        """Extend the left side of the deque with elements from the iterable."""
        items = list(iterable)
        for item in items:
            self.appendleft(item)

    def clear(self) -> None:
        """Remove all elements from the deque."""
        self._changes += 1
        self._left = []
        self._right = []

    def copy(self) -> "deque[T]":
        """Return a shallow copy of a deque."""
        return deque(self._items(), self._maxlen)

    def __copy__(self) -> "deque[T]":
        """Return a shallow copy of a deque."""
        return self.copy()

    def _place(self, index: int) -> int:
        size = len(self)
        if index < 0:
            index += size
        if index < 0 or index >= size:
            raise IndexError("deque index out of range")
        return index

    def __getitem__(self, key: int, /) -> T:
        index = self._place(key)
        left = len(self._left)
        if index < left:
            return self._left[left - 1 - index]
        return self._right[index - left]

    def __setitem__(self, key: int, value: T, /) -> None:
        index = self._place(key)
        left = len(self._left)
        if index < left:
            self._left[left - 1 - index] = value
        else:
            self._right[index - left] = value

    def __delitem__(self, key: int, /) -> None:
        index = self._place(key)
        self._changes += 1
        left = len(self._left)
        if index < left:
            del self._left[left - 1 - index]
        else:
            del self._right[index - left]

    def _items(self) -> list[T]:
        items = self._left[::-1]
        items.extend(self._right)
        return items

    def _replace(self, items: list[T]) -> None:
        self._changes += 1
        self._left = []
        self._right = items

    def insert(self, i: int, x: T, /) -> None:
        """Insert value before index."""
        if self._full():
            raise IndexError("deque already at its maximum size")
        items = self._items()
        items.insert(i, x)
        self._replace(items)

    def remove(self, value: T, /) -> None:
        """Remove first occurrence of value."""
        items = self._items()
        for index, item in enumerate(items):
            if item == value:
                del items[index]
                self._replace(items)
                return
        # The wording is CPython 3.14's and 3.15's; 3.12 says "{value!r} is not in deque"
        # (STD-05).
        raise ValueError("deque.remove(x): x not in deque")

    # The default stop is `sys.maxsize`, as typeshed writes it.
    def index(self, x: T, start: int = 0, stop: int = 9223372036854775807, /) -> int:
        """Return first index of value."""
        size = len(self)
        if start < 0:
            start = max(start + size, 0)
        if stop < 0:
            stop = max(stop + size, 0)
        for index in range(start, min(stop, size)):
            if self[index] == x:
                return index
        raise ValueError("deque.index(x): x not in deque")

    def count(self, x: T, /) -> int:
        """Return number of occurrences of value."""
        return sum(1 for item in self if item == x)

    def reverse(self) -> None:
        """Reverse *IN PLACE*."""
        self._changes += 1
        self._left, self._right = self._right, self._left

    def rotate(self, n: int = 1, /) -> None:
        """Rotate the deque n steps to the right.  If n is negative, rotates left."""
        size = len(self)
        if size <= 1:
            return
        n %= size
        if n == 0:
            return
        items = self._items()
        self._replace(items[size - n :] + items[: size - n])

    def __iter__(self) -> Iterator[T]:
        changes = self._changes
        size = len(self)
        for index in range(size):
            if self._changes != changes:
                raise RuntimeError("deque mutated during iteration")
            yield self[index]

    def __contains__(self, key: object, /) -> bool:
        for item in self:
            if item == key:
                return True
        return False

    def __repr__(self) -> str:
        items = repr(self._items())
        if self._maxlen is None:
            return f"deque({items})"
        return f"deque({items}, maxlen={self._maxlen})"

    def __eq__(self, value: object, /) -> bool:
        if not _is_deque(value):
            return False
        theirs: Any = value
        return self._items() == theirs._items()

    def _order(self, value: "deque[T]") -> int:
        # The first pair of items that differ orders the deques, then their lengths.
        mine = self._items()
        theirs = value._items()
        for index in range(min(len(mine), len(theirs))):
            left: Any = mine[index]
            right: Any = theirs[index]
            if left == right:
                continue
            return -1 if left < right else 1
        return (len(mine) > len(theirs)) - (len(mine) < len(theirs))

    def __lt__(self, value: "deque[T]", /) -> bool:
        return self._order(value) < 0

    def __le__(self, value: "deque[T]", /) -> bool:
        return self._order(value) <= 0

    def __gt__(self, value: "deque[T]", /) -> bool:
        return self._order(value) > 0

    def __ge__(self, value: "deque[T]", /) -> bool:
        return self._order(value) >= 0

    def __add__(self, value: "deque[T]", /) -> "deque[T]":
        made = deque(self._items(), self._maxlen)
        made.extend(value._items())
        return made

    def __iadd__(self, value: Iterable[T], /) -> "deque[T]":
        self.extend(value)
        return self

    def __mul__(self, value: int, /) -> "deque[T]":
        return deque(self._items() * value, self._maxlen)

    def __rmul__(self, value: int, /) -> "deque[T]":
        return deque(self._items() * value, self._maxlen)

    def __imul__(self, value: int, /) -> "deque[T]":
        items = self._items() * value
        self.clear()
        self.extend(items)
        return self


def _pairs(items: Any) -> list[tuple[Any, Any]]:
    """Returns the pairs a mapping, or an iterable of pairs, gives, as `dict()` reads them."""
    if isinstance(items, Mapping):
        return [(key, value) for key, value in items.items()]
    return [(key, value) for key, value in items]


class defaultdict[K, V](dict[K, V]):
    """defaultdict(default_factory=None, /, [...]) --> dict with default factory

    The default factory is called without arguments to produce
    a new value when a key is not present, in __getitem__ only.
    A defaultdict compares equal to a dict with the same items.
    All remaining arguments are treated the same as if they were
    passed to the dict constructor, including keyword arguments.
    """

    default_factory: Callable[[], V] | None

    @overload
    def __init__(self, /) -> None: ...
    @overload
    def __init__(self: "defaultdict[str, V]", /, **kwargs: V) -> None: ...
    @overload
    def __init__(self, default_factory: Callable[[], V] | None, /) -> None: ...
    @overload
    def __init__(
        self: "defaultdict[str, V]", default_factory: Callable[[], V] | None, /, **kwargs: V
    ) -> None: ...
    @overload
    def __init__(self, default_factory: Callable[[], V] | None, map: Mapping[K, V], /) -> None: ...
    @overload
    def __init__(
        self: "defaultdict[str, V]",
        default_factory: Callable[[], V] | None,
        map: Mapping[str, V],
        /,
        **kwargs: V,
    ) -> None: ...
    @overload
    def __init__(
        self, default_factory: Callable[[], V] | None, iterable: Iterable[tuple[K, V]], /
    ) -> None: ...
    @overload
    def __init__(
        self: "defaultdict[str, V]",
        default_factory: Callable[[], V] | None,
        iterable: Iterable[tuple[str, V]],
        /,
        **kwargs: V,
    ) -> None: ...
    def __init__(
        self,
        default_factory: Callable[[], V] | None = None,
        items: Any = None,
        /,
        **kwargs: Any,
    ) -> None:
        super().__init__()
        self.default_factory = default_factory
        if items is not None:
            for key, value in _pairs(items):
                self._put(key, value)
        for name, value in kwargs.items():
            self._put(name, value)

    def _put(self, key: Any, value: Any) -> None:
        held_key: K = key
        held_value: V = value
        self[held_key] = held_value

    def __missing__(self, key: K, /) -> V:
        """__missing__(key) # Called by __getitem__ for missing key; pseudo-code:
        if self.default_factory is None: raise KeyError((key,))
        self[key] = value = self.default_factory()
        return value
        """
        factory = self.default_factory
        if factory is None:
            raise KeyError(key)
        value = factory()
        self[key] = value
        return value

    def __repr__(self) -> str:
        return f"defaultdict({self.default_factory!r}, {dict(self)!r})"

    def copy(self) -> "defaultdict[K, V]":
        """D.copy() -> a shallow copy of D."""
        made: defaultdict[K, V] = defaultdict(self.default_factory)
        for key, value in self.items():
            made[key] = value
        return made

    def __or__(self, value: dict[K, V], /) -> "defaultdict[K, V]":
        made = self.copy()
        for key, item in value.items():
            made[key] = item
        return made

    def __ior__(self, value: Mapping[K, V], /) -> "defaultdict[K, V]":
        for key, item in value.items():
            self[key] = item
        return self


class Counter[T](dict[T, int]):
    """Dict subclass for counting hashable items.  Sometimes called a bag
    or multiset.  Elements are stored as dictionary keys and their counts
    are stored as dictionary values.
    """

    @overload
    def __init__(self, iterable: None = None, /) -> None: ...
    @overload
    def __init__(self: "Counter[str]", iterable: None = None, /, **kwargs: int) -> None: ...
    @overload
    def __init__(self, mapping: "Counter[T]", /) -> None: ...
    @overload
    def __init__(self, mapping: Mapping[T, int], /) -> None: ...
    @overload
    def __init__(self, iterable: Iterable[T], /) -> None: ...
    def __init__(self, iterable: Any = None, /, **kwargs: int) -> None:
        super().__init__()
        self._add(iterable, 1)
        for name, count in kwargs.items():
            self._count(name, count)

    def _add(self, iterable: Any, sign: int) -> None:
        # A mapping gives counts, any other iterable elements to count once each.
        if iterable is None:
            return
        if isinstance(iterable, Mapping):
            for element, count in iterable.items():
                self._count(element, sign * count)
            return
        for element in iterable:
            self._count(element, sign)

    def _count(self, element: Any, count: int) -> None:
        key: T = element
        self[key] += count

    def __missing__(self, key: T) -> int:
        """The count of elements not in the Counter is zero."""
        return 0

    def total(self) -> int:
        """Sum of the counts"""
        return sum(self.values())

    def most_common(self, n: int | None = None) -> list[tuple[T, int]]:
        """List the n most common elements and their counts from the most
        common to the least.  If n is None, then list all element counts.
        """
        ordered = sorted(self.items(), key=lambda pair: pair[1], reverse=True)
        if n is None:
            return ordered
        return ordered[: max(n, 0)]

    def elements(self) -> Iterator[T]:
        """Iterator over elements repeating each as many times as its count."""
        for element, count in self.items():
            for _ in range(count):
                yield element

    @overload
    def update(self, m: "Counter[T]", /) -> None: ...
    @overload
    def update(self, m: Mapping[T, int], /, **kwargs: int) -> None: ...
    @overload
    def update(self, iterable: Iterable[T], /, **kwargs: int) -> None: ...
    @overload
    def update(self, iterable: None = None, /, **kwargs: int) -> None: ...
    def update(self, iterable: Any = None, /, **kwargs: int) -> None:
        """Like dict.update() but add counts instead of replacing them."""
        self._add(iterable, 1)
        for name, count in kwargs.items():
            self._count(name, count)

    @overload
    def subtract(self, iterable: None = None, /) -> None: ...
    @overload
    def subtract(self, mapping: "Counter[T]", /) -> None: ...
    @overload
    def subtract(self, mapping: Mapping[T, int], /) -> None: ...
    @overload
    def subtract(self, iterable: Iterable[T], /) -> None: ...
    def subtract(self, iterable: Any = None, /, **kwargs: int) -> None:
        """Like dict.update() but subtracts counts instead of replacing them."""
        self._add(iterable, -1)
        for name, count in kwargs.items():
            self._count(name, -count)

    def copy(self) -> "Counter[T]":
        """Return a shallow copy."""
        made: Counter[T] = Counter()
        for element, count in self.items():
            made[element] = count
        return made

    def __delitem__(self, elem: T) -> None:
        """Like dict.__delitem__() but does not raise KeyError for missing values."""
        if elem in self:
            self.pop(elem)

    def __repr__(self) -> str:
        if not self:
            return "Counter()"
        return f"Counter({dict(self.most_common())!r})"

    def __eq__(self, other: object) -> bool:
        """True if all counts agree. Missing counts are treated as zero."""
        mine: Any = self
        if not _is_counter(other):
            return dict(mine) == other
        theirs: Any = other
        return all(mine.get(e, 0) == theirs.get(e, 0) for e in mine) and all(
            mine.get(e, 0) == theirs.get(e, 0) for e in theirs
        )

    def __ne__(self, other: object) -> bool:
        """True if any counts disagree. Missing counts are treated as zero."""
        return not self == other

    def _within(self, other: "Counter[T]") -> bool:
        return all(self[e] <= other[e] for e in self) and all(
            self[e] <= other[e] for e in other
        )

    def __le__(self, other: "Counter[T]") -> bool:
        """True if all counts in self are a subset of those in other."""
        return self._within(other)

    def __lt__(self, other: "Counter[T]") -> bool:
        """True if all counts in self are a proper subset of those in other."""
        return self._within(other) and self != other

    def __ge__(self, other: "Counter[T]") -> bool:
        """True if all counts in self are a superset of those in other."""
        return other._within(self)

    def __gt__(self, other: "Counter[T]") -> bool:
        """True if all counts in self are a proper superset of those in other."""
        return other._within(self) and self != other

    def __add__(self, other: "Counter[T]") -> "Counter[T]":
        """Add counts from two counters."""
        result: Counter[T] = Counter()
        for element, count in self.items():
            total = count + other[element]
            if total > 0:
                result[element] = total
        for element, count in other.items():
            if element not in self and count > 0:
                result[element] = count
        return result

    def __sub__(self, other: "Counter[T]") -> "Counter[T]":
        """Subtract count, but keep only results with positive counts."""
        result: Counter[T] = Counter()
        for element, count in self.items():
            left = count - other[element]
            if left > 0:
                result[element] = left
        for element, count in other.items():
            if element not in self and count < 0:
                result[element] = 0 - count
        return result

    def __or__(self, other: "Counter[T]") -> "Counter[T]":
        """Union is the maximum of value in either of the input counters."""
        result: Counter[T] = Counter()
        for element, count in self.items():
            other_count = other[element]
            larger = other_count if count < other_count else count
            if larger > 0:
                result[element] = larger
        for element, count in other.items():
            if element not in self and count > 0:
                result[element] = count
        return result

    def __and__(self, other: "Counter[T]") -> "Counter[T]":
        """Intersection is the minimum of corresponding counts."""
        result: Counter[T] = Counter()
        for element, count in self.items():
            other_count = other[element]
            smaller = count if count < other_count else other_count
            if smaller > 0:
                result[element] = smaller
        return result

    def __pos__(self) -> "Counter[T]":
        """Adds an empty counter, effectively stripping negative and zero counts"""
        result: Counter[T] = Counter()
        for element, count in self.items():
            if count > 0:
                result[element] = count
        return result

    def __neg__(self) -> "Counter[T]":
        """Subtracts from an empty counter.  Strips positive and zero counts,
        and flips the sign on negative counts.
        """
        result: Counter[T] = Counter()
        for element, count in self.items():
            if count < 0:
                result[element] = 0 - count
        return result

    def _keep_positive(self) -> "Counter[T]":
        for element in [element for element, count in self.items() if not count > 0]:
            del self[element]
        return self

    def __iadd__(self, other: "Counter[T]") -> "Counter[T]":
        """Inplace add from another counter, keeping only positive counts."""
        for element, count in other.items():
            self[element] += count
        return self._keep_positive()

    def __isub__(self, other: "Counter[T]") -> "Counter[T]":
        """Inplace subtract counter, but keep only results with positive counts."""
        for element, count in other.items():
            self[element] -= count
        return self._keep_positive()

    def __ior__(self, other: "Counter[T]") -> "Counter[T]":
        """Inplace union is the maximum of value from either counter."""
        for element, other_count in other.items():
            if other_count > self[element]:
                self[element] = other_count
        return self._keep_positive()

    def __iand__(self, other: "Counter[T]") -> "Counter[T]":
        """Inplace intersection is the minimum of corresponding counts."""
        for element, count in self.items():
            other_count = other[element]
            if other_count < count:
                self[element] = other_count
        return self._keep_positive()


class _odict_keys[K, V]:
    """A view of the keys of an `OrderedDict`, in its order."""

    def __init__(self, mapping: "OrderedDict[K, V]") -> None:
        self._mapping = mapping

    def __len__(self) -> int:
        return len(self._mapping)

    def __iter__(self) -> Iterator[K]:
        for key in self._mapping:
            yield key

    def __contains__(self, key: object) -> bool:
        mapping: Any = self._mapping
        return key in mapping

    def __repr__(self) -> str:
        return f"odict_keys({list(self._mapping)!r})"

    def __copy__(self) -> "_odict_keys[K, V]":
        raise TypeError("cannot pickle 'odict_keys' object")

    def __deepcopy__(self, memo: dict[int, Any]) -> "_odict_keys[K, V]":
        raise TypeError("cannot pickle 'odict_keys' object")


class _odict_values[K, V]:
    """A view of the values of an `OrderedDict`, in its order."""

    def __init__(self, mapping: "OrderedDict[K, V]") -> None:
        self._mapping = mapping

    def __len__(self) -> int:
        return len(self._mapping)

    def __iter__(self) -> Iterator[V]:
        for key in self._mapping:
            yield self._mapping[key]

    def __contains__(self, value: object) -> bool:
        for key in self._mapping:
            held: Any = self._mapping[key]
            if held == value:
                return True
        return False

    def __repr__(self) -> str:
        return f"odict_values({list(self)!r})"

    def __copy__(self) -> "_odict_values[K, V]":
        raise TypeError("cannot pickle 'odict_values' object")

    def __deepcopy__(self, memo: dict[int, Any]) -> "_odict_values[K, V]":
        raise TypeError("cannot pickle 'odict_values' object")


class _odict_items[K, V]:
    """A view of the items of an `OrderedDict`, in its order."""

    def __init__(self, mapping: "OrderedDict[K, V]") -> None:
        self._mapping = mapping

    def __len__(self) -> int:
        return len(self._mapping)

    def __iter__(self) -> Iterator[tuple[K, V]]:
        for key in self._mapping:
            yield (key, self._mapping[key])

    def __contains__(self, item: object) -> bool:
        pair: Any = item
        if not isinstance(pair, tuple) or len(pair) != 2:
            return False
        mapping: Any = self._mapping
        return pair[0] in mapping and mapping[pair[0]] == pair[1]

    def __repr__(self) -> str:
        return f"odict_items({list(self)!r})"

    def __copy__(self) -> "_odict_items[K, V]":
        raise TypeError("cannot pickle 'odict_items' object")

    def __deepcopy__(self, memo: dict[int, Any]) -> "_odict_items[K, V]":
        raise TypeError("cannot pickle 'odict_items' object")


class OrderedDict[K, V](dict[K, V]):
    """Dictionary that remembers insertion order"""

    @overload
    def __init__(self, /) -> None: ...
    @overload
    def __init__(self: "OrderedDict[str, V]", /, **kwargs: V) -> None: ...
    @overload
    def __init__(self, map: "OrderedDict[K, V]", /) -> None: ...
    @overload
    def __init__(self, map: Mapping[K, V], /) -> None: ...
    @overload
    def __init__(self: "OrderedDict[str, V]", map: Mapping[str, V], /, **kwargs: V) -> None: ...
    @overload
    def __init__(self, iterable: Iterable[tuple[K, V]], /) -> None: ...
    @overload
    def __init__(
        self: "OrderedDict[str, V]", iterable: Iterable[tuple[str, V]], /, **kwargs: V
    ) -> None: ...
    def __init__(self, items: Any = None, /, **kwargs: Any) -> None:
        super().__init__()
        if items is not None:
            for key, value in _pairs(items):
                self._put(key, value)
        for name, value in kwargs.items():
            self._put(name, value)

    def _put(self, key: Any, value: Any) -> None:
        held_key: K = key
        held_value: V = value
        self[held_key] = held_value

    def popitem(self, last: bool = True) -> tuple[K, V]:
        """Remove and return a (key, value) pair from the dictionary.

        Pairs are returned in LIFO order if last is true or FIFO order if false.
        """
        if not self:
            raise KeyError("dictionary is empty")
        if last:
            for key in reversed(self):
                return (key, self.pop(key))
        key = next(iter(self))
        return (key, self.pop(key))

    def move_to_end(self, key: K, last: bool = True) -> None:
        """Move an existing element to the end (or beginning if last is false).

        Raise KeyError if the element does not exist.
        """
        value = self.pop(key)
        if last:
            self[key] = value
            return
        rest = list(self.items())
        self.clear()
        self[key] = value
        for each, held in rest:
            self[each] = held

    def keys(self) -> _odict_keys[K, V]:
        """D.keys() -> a set-like object providing a view on D's keys"""
        return _odict_keys(self)

    def values(self) -> _odict_values[K, V]:
        """D.values() -> an object providing a view on D's values"""
        return _odict_values(self)

    def items(self) -> _odict_items[K, V]:
        """D.items() -> a set-like object providing a view on D's items"""
        return _odict_items(self)

    def copy(self) -> "OrderedDict[K, V]":
        """od.copy() -> a shallow copy of od"""
        made: OrderedDict[K, V] = OrderedDict()
        for key in self:
            made[key] = self[key]
        return made

    def __repr__(self) -> str:
        if not self:
            return "OrderedDict()"
        return f"OrderedDict({dict(self)!r})"

    def __eq__(self, value: object, /) -> bool:
        mine: Any = dict(self)
        if _is_ordered(value):
            theirs: Any = value
            return mine == dict(theirs) and list(mine) == list(theirs)
        return mine == value

    def __ne__(self, value: object, /) -> bool:
        return not self == value

    def __or__(self, value: dict[K, V], /) -> "OrderedDict[K, V]":
        made = self.copy()
        for key, item in value.items():
            made[key] = item
        return made

    def __ior__(self, value: Mapping[K, V], /) -> "OrderedDict[K, V]":
        for key, item in value.items():
            self[key] = item
        return self


# A test of an object's class is a call of its own: the value tested is read through `Any`
# afterwards, so no copy of a generic class is made for it, whose methods would be compiled
# into every program that imports the module.


def _is_deque(value: object) -> bool:
    return isinstance(value, deque)


def _is_counter(value: object) -> bool:
    return isinstance(value, Counter)


def _is_ordered(value: object) -> bool:
    return isinstance(value, OrderedDict)
