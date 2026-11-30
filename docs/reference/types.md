# Types and annotations

Every value in a TyPy program has one type, fixed when the program is
compiled. Functions are annotated; variables take the type of their first
value.

## What TyPy accepts

| Item | Rule |
| --- | --- |
| Annotations on every function parameter, except `self`, and on every return TYP-26 does not infer | TYP-01 |
| A module function or an instance method without a return annotation returns what its `return` statements give | TYP-26 |
| A nested function without a return annotation returns what its `return` statements give where its `def` runs | TYP-33 |
| A variable without an annotation takes the type of its first assignment | TYP-02 |
| Assigning a value of another type to a variable is refused | TYP-03 |
| Inference stays inside one function | TYP-04 |
| An empty `[]`, `{}`, `set()` or `dict()` needs an annotation or a typed context | TYP-05 |
| A variable of a function assigned an empty `[]`, `{}`, `set()`, `list()` or `dict()` takes its types from the first statement that adds to it | TYP-27 |
| `list[T]`, `dict[K, V]`, `set[T]`, `tuple[A, B]`, `tuple[T, ...]` and `T \| None` | TYP-06 |
| An `int` is refused where a `float` is declared, since CPython keeps it an `int` | TYP-09 |
| A value whose type neither an annotation nor inference gives is refused | TYP-10 |
| A variable read before it is assigned on every path is refused | TYP-12 |
| `T \| None` narrows to `T` after `is not None`, a failed `is None` test or a truth test | TYP-13 |
| An attribute such as `node.next` narrows as a variable does, and after the assignment of a value that is not `None`; `a or b` of an optional `a` has the type `a` holds; see [Narrowed attributes](#narrowed-attributes) | TYP-38 |
| A variable narrows to a derived class after `isinstance` | TYP-07 |
| A name, class variable or attribute declared `Final` is not assigned again | TYP-08 |
| `type Name = annotation` at module level names an annotation | SMT-10 |
| `A \| B`, such as `int \| str`, narrowed by `isinstance` | TYP-14, TYP-07 |
| `Iterator[T]` and `Iterable[T]` from `typing` or `collections.abc` | TYP-15 |
| A class with `__iter__` and `__next__` as an `Iterator[T]`, and one with `__iter__` as an `Iterable[T]` | TYP-20 |
| `Generator` of `typing` or `collections.abc` as the class of `isinstance`, and of `collections.abc` in a class pattern | TYP-21 |
| `TracebackType` and `ModuleType` from `types` | CST-10, MOD-10 |
| `Callable[[A, ...], R]` from `typing` or `collections.abc`, the type of a function value; see [Functions as values](functions.md#functions-as-values) | FUN-05, NFR-19 |
| `object`: a value of any type, narrowed by `isinstance`, a class pattern or `type(x) is C` before an operation `object` does not define; see [Objects](#objects) | TYP-23 |
| `typing.Any`: a value of any type, held as an `object` is, which passes to a declared type through a test; see [Any](#any) | TYP-25 |
| `Literal` of `int`, `str`, `bytes` and `bool` constants and `None`, narrowed by `==`, `in` and `match`; see [Literal types](#literal-types) | TYP-28 |
| A class derived from `typing.TypedDict`, whose values are dicts typed key by key; see [TypedDict classes](#typeddict-classes) | TYP-32 |

## Objects

A variable, a parameter, an attribute, a result or a collection item of
type `object` holds a value of any type, as Java's `Object` does (TYP-23,
ADR-0090). Without a test it does what every value does: `==`, `!=`,
`is`, `str`, `repr`, an f-string, a truth test, `type()` and
`isinstance`. An `int`, a `float` and a `bool` compare by their numbers,
as in CPython, so `1 == 1.0 == True`, and a format specification in an
f-string formats the value by its own type, as in `f"{value:03}"`.

<!-- typy-expect: accepted -->
```python
def describe(value: object) -> str:
    if isinstance(value, str):
        return value.upper()
    if type(value) is int:
        return str(value + 1)
    match value:
        case float():
            return f"{value:.1f}"
        case None:
            return "none"
        case _:
            return repr(value)


items: list[object] = ["a", 1, 2.5, None, (1, "b")]
print([describe(item) for item in items], items[1] == 1.0)
```

Any other operation, such as `value + 1` or `value.upper()`, needs a test
first and is E0401, E0407, E0411 or E0412 without one. `isinstance(x, int)`
narrows to `int | bool`, since a `bool` is an `int` and stays a `bool`;
`type(x) is int` narrows to `int` alone. A test of a collection, such as
`isinstance(x, list)`, narrows to `Any`, since TyPy holds the items of a
collection by their own type and only the operations of an `Any` value
read them whatever they are; the value stays the same object (TYP-25).
Sorting a list of `object` items is E0407, as an `object` has no order.

## Any

`typing.Any` holds a value of any type, as `object` does (TYP-25,
ADR-0125). Any value passes where `Any` is declared, and an `Any` value
does what every object does: `str`, `repr`, `print`, `==`, `is`, `hash`
and a truth test. `isinstance` and `type(x) is C` narrow it as they
narrow an `object`.

An `Any` value also passes where another type is declared, as in typed
Python. TyPy reads a value by the layout of its type, so the value is
tested there as a cast is, and one of another type raises `TypeError`,
such as `Any holds str, not int`, where CPython goes on with the value.
The declared type is one a test of the value's class decides, as for a
cast, or a container of such items (ADR-0127). Any other declared type
converts through a function TyPy writes for it, which makes a new value:
a container of union items or of fixed tuples, a fixed tuple, an
optional of one, and a `Callable`, which calls the value it holds and
converts the result (ADR-0129). A union with a container member, such as
`list[int] | str`, is E0402. Where a type parameter is declared, as in
`def first[T](rows: list[Any]) -> T`, the generic function's body takes
the value, and each copy converts it to its own type (ADR-0142). `and`
and `or` with an `Any` operand give an `Any` value, the operand that
decides, as CPython gives it: `True and value` is `value`.

A list, a set, a dict or a `tuple[T, ...]` held as `Any` passes where a
container of the same kind is declared, such as `list[int]` or
`dict[str, list[float]]`. One that typed code built with those item
types is the same object, so a change through either name shows through
the other. Any other one, such as data built where `Any` is expected, is
copied into a new container of the declared types, each item converted
as an `Any` value converts: a write through the old name no longer shows
through the new one, and an item of another type raises `TypeError`. A
container whose items are a union of several types or fixed tuples is
always copied.

<!-- typy-expect: accepted -->
```python
from typing import Any


def total(values: dict[str, float]) -> float:
    return sum(values.values(), 0.0)


loose: Any = {"a": 1.5, "b": 2.5}
rows: Any = [[1, 2], [3]]
grid: list[list[int]] = rows
print(total(loose), grid[0][1])
```

<!-- typy-expect: accepted -->
```python
from typing import Any


class Node:
    def __init__(self, data: Any) -> None:
        self.data = data


def describe(value: Any) -> str:
    if isinstance(value, int):
        return f"int {value + 1}"
    return repr(value)


items: list[Any] = [1, "a", None]
head = Node(3)
count: int = head.data
print(describe(head.data), describe(items[1]), count + 1)
```

An attribute, a method, an operator and an ordering of an `Any` value
bind to the value's type when the program runs, also in an augmented
assignment such as `total += value`, and so does assigning an attribute
of an `Any` value, through a property's setter too. Each is checked once
for each type that defines it, and the value's type picks which runs, so
it behaves as in typed code (ADR-0125). A type that does not define the operation
raises CPython's error with its text, such as `AttributeError: 'int'
object has no attribute 'upper'`. A type that defines it but does not
take the other operands raises `TypeError` with the reason, where
CPython would go on, and an operation no type takes these operands for
is an error when the program is compiled.

<!-- typy-expect: accepted -->
```python
from typing import Any


def describe(value: Any) -> str:
    try:
        return value.upper()
    except AttributeError as error:
        return str(error)


def total(values: list[Any]) -> int:
    found = 0
    for value in values:
        found += value
    return found


print(describe("ada"), describe(3), total([1, 2, True]))
```

Assigning an attribute a type does not have raises CPython 3.15's
`AttributeError`, such as `'int' object has no attribute 'x' and no
__dict__ for setting new attributes`.

An item, an item assignment, `len` and `in` of an `Any` value bind the
same way: a class's operator method, such as `__getitem__`, or a
built-in collection, read by the items it holds. A display built where
`Any` is expected, such as `data: Any = [1, 2]`, holds `Any` items, and
an assignment through `Any` puts any value into it. A collection whose
items are `int`, `float` or `bool` takes only a value of that type, and
one of object items of a declared type, such as a `list[str]`, takes none
through `Any`, since TyPy reads each item by the layout its type gives:
both raise `TypeError` where CPython goes on (ADR-0126). A key or a
member that cannot be hashed, such as a list, raises CPython's
`TypeError`, `cannot use 'list' as a dict key (unhashable type: 'list')`.

<!-- typy-expect: accepted -->
```python
from typing import Any


def first(data: Any) -> Any:
    return data[0] if len(data) > 0 else None


record: Any = {"name": "ada", 0: "zero"}
record["year"] = 1815
print(first([3, 4]), first("xy"), first(record), "name" in record)
```

A `for` loop, a comprehension, `yield from`, unpacking, and the builtins
that take an iterable, such as `list`, `enumerate` and `zip`, go over an
`Any` value as its type does: the items of a built-in collection, the
keys of a dict, the values a generator yields, and the items of an
instance whose class defines `__iter__` or `__next__`. Each item is
`Any`. Any other value raises CPython's `TypeError`, such as `'int'
object is not iterable`.

<!-- typy-expect: accepted -->
```python
from typing import Any


def keys(data: Any) -> list[Any]:
    return [key for key in data]


left, right = keys({"a": 1, "b": 2})
print(left, right, keys(range(3)), keys(b"hi"))
```

Two lists, two dicts or two sets compare item by item, as CPython
compares them, also when their items are of different types, so
`[1, 2] == [1.0, 2.0]` and `{1: "a"} == {1.0: "a"}` are `True` through
`Any` and through `object`.

The methods of a list, a tuple, a dict and a set run on an `Any` value
as on its type: each argument is written as the collection's item kind
takes it, by the rule above, or looked for as `==` compares it, and a
method the value's type does not have raises CPython's `AttributeError`
before the arguments are evaluated.

<!-- typy-expect: accepted -->
```python
from typing import Any


def grow(data: Any) -> Any:
    data.append(4)
    return data.copy()


table: Any = {"a": 1}
table.update(b=2)
print(grow([3]), table.get("b"), table.pop("a"), table)
```

An ordering of `Any` values, and `sort`, `sorted`, `min` and `max` of
items that hold them, compare as the values' types do: numbers by their
values, strings and lists item by item, and instances through `__lt__`.
Values of types that do not order raise CPython's `TypeError`, such as
`'<' not supported between instances of 'str' and 'int'`.

<!-- typy-expect: accepted -->
```python
from typing import Any

scores: list[Any] = [3, 1.5, True]
scores.sort()
print(scores, max(scores), sorted(["b", "a"]))
```

`abs`, `int`, `float`, `round`, `divmod`, `chr`, `ord`, `hex`, `oct`,
`bin`, `range` and `format` given an `Any` value run as the value's type
takes them, a `bool` as the `int` it is, and any other type raises the
`TypeError` CPython raises for the builtin, such as `'str' object cannot
be interpreted as an integer`. Where a builtin or a method of a built-in
type reads a typed argument, such as the modulus of `pow`, a bound of
`slice`, `sep` of `split` or a key of a typed dict, an `Any` argument
converts to that type, and `**` of two `int`s held as `Any` gives an
`int`, or a `float` for a negative exponent, as CPython does.

<!-- typy-expect: accepted -->
```python
from typing import Any

count: Any = 3
print(abs(-count), hex(count), list(range(count)), round(2.5 + count))
```

An index or a slice bound that is an `Any` value is read as CPython
reads it: an `int`, and a `bool` as 0 or 1, index a list, a tuple, a
`str`, `bytes`, a bytearray and a range, `None` is a missing slice bound,
and any other type raises the container's `TypeError`, such as `list
indices must be integers or slices, not str`.

`+` of two lists or two tuples, `*` of a sequence and an `int`, the
operators of sets and `|` of dicts run on `Any` values as their types do.
An augmented operator changes a list, a set or a dict in place, so
`items += (1, 2)` extends the list that every name for it sees.

A slice of an `Any` value is taken as its type takes it, and `set()`,
`list()` and `dict()` where `Any` is expected hold items of any type, as
a display there does.

A list, a tuple, a set or a dict whose declared item types differ by
`Any`, such as `list[Any]` and `list[int]`, compares and orders item by
item as CPython compares them, and a tuple looked for through an `Any`
value among the tuples a typed collection holds is found by its items.

`sum`, `dict` and `reversed` of an `Any` value, or of items of type
`Any`, run on the objects as CPython runs them. `sum` adds `int` items
as integers and `float` items with compensated rounding, joins lists
and tuples, and raises CPython's `TypeError` for a `str`, `bytes` or
bytearray start. It rounds an `int` item of a `float` sum as CPython
3.14 and later do; CPython 3.12 adds it without compensation. `dict`
takes pairs as `dict.update` does and holds `Any` keys and values, and
`reversed` reads a sequence, a dict or a view of one from its last
item. `min` and `max` of several values, one of them `Any`, compare
them all as objects and give one of them as an `Any` value.

<!-- typy-expect: accepted -->
```python
from typing import Any

prices: Any = [0.1, 0.2, 0.3]
pairs: Any = [("a", 1), ("b", 2)]
print(sum(prices), max(prices[0], 0.15), dict(pairs))
for price in reversed(prices):
    print(price)
```

`sort` with a `key` through an `Any` value computes each item's key,
then sorts the list by the keys, as CPython does; the key may take its
parameter as any type, which each item converts to as an `Any` argument
does. A `key` held as `Any` orders `sorted`, `min`, `max` and
`list.sort` the same way, and a method of a collection held as `Any`
takes arguments unpacked with `*` and `**`.

`del` of an item or a slice of an `Any` value, assigning a slice of one,
`**` of an `Any` mapping in a dict display, and `%` formatting of `Any`
values run as the value's type does, with CPython's errors.
`isinstance` and `issubclass` read classes held as `Any`, or a tuple of
them, when the program runs, without narrowing the value.

`Any` pairs update a dict of declared types, converted to its types as
above, and `dict` of `Any` pairs with keyword arguments holds keys of any
type. `next` of an `Any` value steps the iterator, generator or file it
holds, or an instance of a class with `__next__`, and raises CPython's
`TypeError` for any other value.

An `Any` value is called as CPython calls the function, nested function
or `lambda` it holds: the call binds the arguments, also those `*` and
`**` unpack, with CPython's `TypeError` for a call that does not fit,
and each argument converts to its parameter's type as an `Any` value
converts, so one of another type raises `TypeError` (ADR-0128). A
function with `*args`, `**kwargs` or a keyword-only parameter may be
held as `Any`, and a `lambda` held there takes `Any` parameters.

<!-- typy-expect: accepted -->
```python
from typing import Any


def greet(name: str, *, loud: bool = False) -> str:
    return name.upper() if loud else name


handlers: dict[str, Any] = {"greet": greet, "twice": lambda x: x * 2}
print(handlers["greet"]("ada", loud=True), handlers["twice"](21))
```

A class held as `Any` makes an instance as CPython makes one: its
`__init__` binds the arguments as a call does, and a class without one
takes none. An exception class without `__init__` takes any positional
arguments, an enum finds its member by value, and a dataclass calls a
field's factory only for a field the call leaves out. A protocol and an
abstract class raise CPython's `TypeError`. A generic class held as
`Any` raises `TypeError` too, since TyPy makes a copy of it for each set
of types and a call through `Any` names none; call it by name. A method
bound to an instance, and a class method, take their instance or class
first. A function with a parameter of a type an `Any` value does not
convert to, such as `list[int] | str`, raises `TypeError` when it is
called through `Any`.

A built-in function, a built-in type, a built-in exception class and a
method of a built-in type may be held as `Any`, and run a call as
CPython runs it, with the built-in's keywords; a call that does not fit
raises `TypeError`, whose words may differ from CPython's (ADR-0129).
`sum` of `Any` values adds an instance through its class's `__add__` or
`__radd__`.

<!-- typy-expect: accepted -->
```python
from typing import Any


class Money:
    def __init__(self, cents: int) -> None:
        self.cents = cents

    def __radd__(self, other: int) -> int:
        return other + self.cents


convert: dict[str, Any] = {"int": int, "size": len, "upper": str.upper}
coins: list[Any] = [Money(5), Money(7)]
print(convert["int"]("12"), convert["size"]("abc"), convert["upper"]("a"))
print(sum(coins))
```

## Literal types

`typing.Literal` names constants as a type: `Literal['r', 'w']` holds
`'r'` and `'w'`, and a value of it is a `str` (TYP-28, ADR-0110). Its
values are `int`, `str`, `bytes` and `bool` constants, a negative `int`
such as `-1`, `None`, and other `Literal` types. A constant passes where
a literal type is declared when it is one of its values, and so does a
variable, an attribute or a function's result declared of literal types
within it. Any other value is E0431, even of the right base type:

<!-- typy-expect: rejected E0431 at 9:9 -->
```python
from typing import Literal


def open_as(mode: Literal["r", "w"]) -> str:
    return mode


text = "r"
open_as(text)
```

A test narrows a variable to the constants it is compared with: `==` and
`!=` with one constant, `in` and `not in` with a tuple, a list or a set of
them, and the cases of a `match`. A variable of literal types narrows to
its other values where the test fails, and a `match` with a case for each
of its values covers it:

<!-- typy-expect: accepted -->
```python
from typing import Literal

type Mode = Literal["r", "w"]


def open_as(mode: Mode) -> str:
    match mode:
        case "r":
            return "read"
        case "w":
            return "write"


def parse(text: str) -> Mode | None:
    if text in ("r", "w"):
        return text
    return None


print(open_as("r"), parse("w"), parse("x"))
```

A narrowing never changes how a value is held, so a variable of literal
types of two base types, such as `Literal['r', 1]`, is narrowed by
`isinstance` and not by `==`. A literal type inside another type, such as
`list[Literal['r']]`, is tested for each item a display writes; a `list`
declared otherwise passes for it, since its items are held alike.

## Narrowed attributes

A test narrows an attribute path, a variable followed by attributes such
as `node.next` or `self.tail.right`, as it narrows a variable: after
`is not None`, a failed `is None` test or a truth test, in `if`, `while`,
`assert`, a conditional expression, `and` and `or`, and after a branch
that leaves (TYP-38, ADR-0124). Assigning a path a value that is not
`None` narrows it as well, so a tree is built through the attributes it
has just assigned.

<!-- typy-expect: accepted -->
```python
class Node:
    def __init__(self, value: int) -> None:
        self.value = value
        self.left: Node | None = None
        self.right: Node | None = None


def leftmost(node: Node) -> int:
    while node.left is not None:
        node = node.left
    return node.value


root = Node(2)
root.left = Node(1)
root.left.right = Node(3)
print(leftmost(root), root.left.right.value)
```

An assignment to the path, to a path it is read through, or to its
variable ends the narrowing. Inside a loop whose body assigns an
attribute of the same name, or the variable, a test made before the loop
does not narrow the path, since the body runs again after the
assignment. A call does not end the narrowing, as mypy keeps it.

A call may still set the attribute back to `None`, so each read of a
narrowed path tests the value. An attribute or a method of `None` then
raises `AttributeError`, and a loop over it `TypeError`, with CPython's
messages. Any other use, such as passing the value on, raises
`TypeError: the attribute 'left' is None` where CPython goes on with
`None`, since TyPy reads the value by the layout of its type.

`a or b` gives `b` when `a` is `None`, so when `a` is optional and `b` is
never `None`, the result has the type `a` holds, as mypy types it. An
empty display after the optional takes that type.

<!-- typy-expect: accepted -->
```python
class Settings:
    def __init__(self) -> None:
        self.ports: list[int] | None = None
        self.name: str | None = None


settings = Settings()
ports = settings.ports or []
print(len(ports), (settings.name or "default").upper())
```

## TypedDict classes

A class derived from `typing.TypedDict` names the keys of a dict and the
type of each key's value (TYP-32, ADR-0157). A value of it is a plain
dict, as in CPython: `type(value)` is `dict`, and it prints, compares and
iterates as a dict does. A key named by a `str` literal reads and takes a
value of its own type:

<!-- typy-expect: accepted -->
```python
from typing import NotRequired, TypedDict


class Movie(TypedDict):
    name: str
    year: int
    rating: NotRequired[float]


heat = Movie(name="Heat", year=1995)
alien: Movie = {"name": "Alien", "year": 1979, "rating": 8.5}
heat["rating"] = 8.3
print(heat["year"] + 1, alien.get("rating", 0.0), heat)
```

A value is made by calling the class with each key by keyword, or by a
dict display where the class is declared; each required key must be
given, no other key, and each value of its key's type. `total=False`
makes the keys of a class not required, and `Required[T]` and
`NotRequired[T]` set one key. From the Python floor 3.13, `ReadOnly[T]`
keeps a key from being assigned or deleted. A class derived from a
`TypedDict` class has its base's keys too, and a value of it is one of
its base's.

`get`, `pop` and `setdefault` of a key are typed by the key; `pop` and
`del` take only a key the class does not require. `clear` and `popitem`
are refused, as they would remove the keys the class requires. Every
other method, `len`, `in` and a loop act on the dict, its values typed
`Any`. Where a mapping or `object` is declared, a value is the dict it
is.

A key that is not a `str` literal, a key the class does not name, and
`isinstance` with a `TypedDict` class, which CPython refuses with
`TypeError`, are errors. The class's body holds only the annotations of
its keys. The functional form `TypedDict("Movie", {...})`, a generic
`TypedDict` class and `**` in a call of a class are planned for 1.0
(TYP-41).

## Type guards

A function whose result is `TypeGuard[T]` or `TypeIs[T]` returns a
`bool`, and a test of a call of it narrows its first argument, when that
is a variable, to `T` where the call is true (TYP-31, ADR-0114). A
method's guard narrows its first argument after `self` or `cls`, and a
static method's its first argument (TYP-37). For
`TypeIs` the variable narrows to the rest of its type where the call is
false; a false `TypeGuard` call shows nothing.

<!-- typy-expect: accepted -->
```python
from typing import TypeGuard


def is_text(value: object) -> TypeGuard[str]:
    return isinstance(value, str)


def shown(value: int | str) -> str:
    if is_text(value):
        return value.upper()
    return "not text"


print(shown("a"), shown(2))
```

`TypeIs` is in `typing` from Python 3.13, so it needs the Python floor
3.13 or later, set with `python-floor = "3.13"` in `typy.toml`; below it,
importing it is E0425, as CPython 3.12 raises `ImportError`.

TyPy reads a narrowed variable as a value of `T`, so the call also tests
the argument as `isinstance` would: a `TypeGuard` call that returns
`True` for a value that is not a `T`, and a `TypeIs` call whose result
differs from the test, raise `TypeError` that names the function, where
CPython goes on with the value. `T` is a type a test of the value's class
tells apart: a number, `str`, `bytes`, `None`, a range, a slice, an
instance of a class that is neither generic nor a protocol, or a union of
these.

`T` may also be a list, a set, a dict or a `tuple[T, ...]` of those types
(TYP-37, ADR-0159). An `object` or `Any` argument is then tested by its
items, and where the call is true the variable takes the container as
`T` holds it: the same object when it was built with those item types,
and a new container of its items otherwise, such as one built through
`Any`:

<!-- typy-expect: accepted -->
```python
from typing import Any, TypeGuard


def all_numbers(value: object) -> TypeGuard[list[int]]:
    return isinstance(value, list) and all(
        isinstance(item, int) for item in value
    )


def names(value: Any) -> TypeGuard[dict[str, str]]:
    return isinstance(value, dict)


held: object = [1, 2]
if all_numbers(held):
    held.append(3)
    print(sum(held))
data: Any = {"a": "x"}
if names(data):
    data["b"] = "y"
print(data)
```

The guard's parameter must be able to hold a `T` as the same object:
`object`, `Any`, or a union with `T` among its members. A parameter such
as `list[object]` for a `TypeGuard[list[str]]` is E0202, as TyPy holds
the two lists' items differently and CPython narrows the same list;
declare the parameter `object`, or build a new list from the items that
pass the test. A guard of a protocol or of a copy of a generic class is
E0202, since no test of a value tells whether it is one.

## Casts

`typing.cast(T, value)` gives `value` as a `T` (TYP-24, ADR-0091). A value
the checker proves is a `T` passes as it is; any other is tested as
`isinstance` tests it when the program runs, and a value that is not a
`T` raises `TypeError`, such as `cast to int found str`. CPython trusts
a cast and goes on with the value, but TyPy reads a value by the layout
its type gives, so a wrong cast cannot go on. A `bool` is not an `int` in
TyPy's types (TYP-03), so `cast(int, True)` raises as well.

<!-- typy-expect: accepted -->
```python
from typing import cast

record: dict[str, object] = {"name": "ada", "age": 36}
name = cast(str, record["name"])
age = cast(int, record["age"])
print(name.upper(), age + 1)
```

`T` is a type a test decides from the value's class: a built-in type such
as `int` or `str`, a class, `object`, `None` and unions of them. A cast to
a collection of items, such as `list[int]`, is E0404, since a test reads
the class and not the items, and so is a cast that can never hold, such
as `cast(str, 3)`.

## Iterators and iterables

`Iterable[T]` takes any built-in iterable of items of type `T`: a list, a
`tuple[T, ...]` or a tuple whose items all have type `T`, a set, a dict,
whose items are its keys, a view of a dict, a `str` for `T` of `str`,
`bytes` or `range` for `int`, and an iterator. The value is the object
itself, so a list passed as an iterable can be read twice, as in CPython.
`Iterator[T]` takes an iterator only:

<!-- typy-expect: accepted -->
```python
from collections.abc import Iterable, Iterator


def total(values: Iterable[int]) -> int:
    return sum(values) + sum(values)


def countdown(start: int) -> Iterator[int]:
    return iter(range(start, 0, -1))


print(total([1, 2]), total(range(3)), total({4: "x"}), list(countdown(3)))
```

A class of the program fits too, as `typing` reads the protocols. A class
whose `__next__` returns `T` and whose `__iter__` returns the instance is
an `Iterator[T]`, and a class whose `__iter__` returns an `Iterator[T]`,
a generator of `T`, or an instance of such an iterator class is an
`Iterable[T]` (TYP-20):

<!-- typy-expect: accepted -->
```python
from collections.abc import Iterable, Iterator


class Countdown:
    def __init__(self, start: int) -> None:
        self.current = start

    def __iter__(self) -> "Countdown":
        return self

    def __next__(self) -> int:
        if self.current == 0:
            raise StopIteration
        self.current -= 1
        return self.current + 1


class Word:
    def __init__(self, text: str) -> None:
        self.text = text

    def __iter__(self) -> Iterator[str]:
        return iter(self.text)


def joined(parts: Iterable[str]) -> str:
    return "-".join(parts)


steps: Iterator[int] = Countdown(3)
print(next(steps), list(steps), joined(Word("abc")))
```

The instance is passed as it is, so `iter(steps) is steps` holds. A loop
over it calls its `__iter__` first, `next()` calls `__next__` alone, and a
`StopIteration` that `__next__` raises ends a loop, as in CPython. Each
method takes the instance alone, and the items pass as they are: a class
whose `__next__` returns an `int` is no `Iterator[int | None]`, E0404.

An iterable may be read by `for`, `iter`, a comprehension and the
builtins that read an iterable, such as `sum` and `sorted`. Its length and
its truth depend on which collection it is, so `len`, `bool`, `not` and a
condition on it are refused.

The older names of `typing` spell the types above: `Optional[int]` is
`int | None`, `Union[int, str]` is `int | str`, and `List`, `Dict`, `Set`,
`Tuple` and `Type` are `list`, `dict`, `set`, `tuple` and `type` (LIB-17).
`Iterable`, `Iterator` and `Generator`, of either module, and `List`,
`Dict`, `Set`, `Tuple`, `Type`, `Optional[...]` and `Union[...]` of
`typing` may also be the class of `isinstance`, and so may a union written
with `|`, such as `isinstance(x, int | None)`, answered as CPython
answers them: a list is `Iterable` and not an `Iterator`, its iterator is
both, a generator is all three, and a class is `Iterable` when it, or a
base, defines `__iter__`, an `Iterator` when it also defines `__next__`,
and a `Generator` when it also defines `send`, `throw` and `close`
(TYP-17, TYP-21). A value held as an `Iterable[T]` is tested by the object
it holds, and one found an `Iterator` or a `Generator` is then read as an
`Iterator[T]`. A class pattern takes the classes of `collections.abc`;
the names of `typing` are no classes, so a class pattern of one is E0401,
where CPython raises `TypeError`.

<!-- typy-expect: accepted -->
```python
from typing import Optional, Union, List
from collections.abc import Iterable, Iterator


class Bag:
    def __iter__(self) -> Iterator[int]:
        return iter([1, 2])


def describe(value: Optional[Union[int, List[int], Bag]]) -> str:
    if isinstance(value, Optional[int]):
        return "a number or nothing"
    if isinstance(value, Iterable):
        return "something to loop over"
    return "other"


print(describe(None), describe(3), describe([1]), describe(Bag()))
```

As in CPython, a bare `Optional` and a subscripted name such as
`List[int]` in `isinstance` are E0401, and a bare `Union` is E0202, since
CPython 3.12 and 3.13 raise `TypeError` where 3.14 and 3.15 answer
`False`. `NamedTuple` is a base for a named tuple's class, as
[Classes](classes.md#named-tuples) describes (CLS-27).

## Typing values

A name of `typing` or `collections.abc`, such a name or a built-in class
given type arguments, and a union of types written with `|` are values of
their own, as in CPython (TYP-18, ADR-0087). A typing value is written as
CPython 3.15 writes it, and compares and hashes as CPython compares it: a
union by its members, whatever their order or spelling, so
`Optional[int] == int | None`, while `List[int] == list[int]` is false. A
union of one class, such as `int | int`, is that class.

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable, Iterator
from typing import Dict, Optional


class Box:
    pass


kinds = [list[int], dict[str, list[int]], tuple[int, ...], Box | None]
print(kinds, Dict[str, None], Callable[[int], str], Iterator)
print(Optional[int] == int | None, {list[int]: "list"}[list[int]])
print(isinstance(None, int | None), int | int)
```

Some of these values are written differently by older CPython releases:
`Optional[...]`, `Union[...]` and a bare `typing.Union` are written as
`int | None` and `<class 'typing.Union'>` only from 3.14, and a type
alias inside a typing value is written with its module, such as
`list[__main__.Score]`, only from 3.15. Writing one with `print`, `str`,
`repr`, an f-string or `%` below the floor that writes it alike is E0202;
set the floor to that release to write it. Storing, passing, comparing
and hashing it are accepted from any floor, but such a value is no
`object`, which a program may write anywhere.

`is` compares two names of `typing` or `collections.abc`, each one object
in CPython. Between other typing values it is E0202, since CPython keeps
one object of some, such as `typing.Iterator[int]`, and makes others
anew, such as `list[int]`. A function of `typing`, such as `cast`, read
as a value is E0202, and so is the module `typing` itself. An annotation
for typing values, calling one, and reading one through `type()`,
`__origin__` or `__args__` are planned for 1.0 (TYP-22).

A function defined at module level, an instance method and a nested
function return what their `return` statements give when they have no
return annotation (TYP-26, TYP-33).

A variable of a function assigned an empty `[]`, `{}`, `set()`, `list()`
or `dict()` without an annotation takes its types from the first statement
of the function that adds to it (TYP-27): `append`, `insert` or `extend`
of a list, `add` or `update` of a set, and `items[key] = value`,
`setdefault` or `update` of a dict.

<!-- typy-expect: accepted -->
```python
def lengths(words: list[str]):
    found = {}
    for word in words:
        found[word] = len(word)
    return found


print(lengths(["one", "three"]))
```

A read of the variable before that statement, a collection no statement
of the function adds to, and a module variable need the annotation,
E0410.

## Abstract collections

`Sequence`, `MutableSequence`, `Mapping`, `MutableMapping`, `Set` (and
`typing.AbstractSet`), `MutableSet`, `Collection`, `Container`,
`Reversible`, `KeysView`, `ValuesView` and `ItemsView` of
`collections.abc` and `typing` are types that hold each built-in
collection CPython registers with them, with the items they name
(LIB-20, ADR-0086):

| Annotation | Holds |
| --- | --- |
| `Sequence[T]` | `list[T]`, `tuple[T, ...]`; `str` for `T` of `str`; `bytes` and `range` for `T` of `int` |
| `MutableSequence[T]` | `list[T]` |
| `Mapping[K, V]`, `MutableMapping[K, V]` | `dict[K, V]` |
| `Set[T]` | `set[T]`, the keys of a dict of keys `T`, and the items of a dict when `T` is a pair |
| `MutableSet[T]` | `set[T]` |
| `Collection[T]`, `Container[T]` | what `Sequence[T]` and `Set[T]` hold, and the values of a dict of values `T` |
| `Reversible[T]` | what `Sequence[T]` holds, a dict of keys `T`, and the views of a dict |
| `KeysView[K]`, `ValuesView[V]`, `ItemsView[K, V]` | the keys, values or items of a dict |

A value of one is held as the collection it is, and an operation on it,
such as `len`, an index, a slice, `in`, a loop or `reversed`, runs on that
collection, as for a union. Messages name the type as it is written,
such as `Sequence[int]`. A collection that only reads its items, every
one but `MutableSequence`, `MutableMapping` and `MutableSet`, takes a
collection of instances of a class derived from its item class, as
`typing` reads it: a `list[Square]` is a `Sequence[Shape]`. A
`list[bool]` is no `Sequence[int]`, since a `bool` item is held otherwise.
`isinstance` with one answers as CPython does: a list is a `Sequence`,
and a class of the program is a `Collection`, a `Container` or a
`Reversible` when it defines their methods. Without its item types, an
abstract collection is E0408. `Sized`, `Hashable` and `MappingView`, and
classes of the program held as `Sequence` or the other collections that
read no methods, are planned for 0.14 (LIB-24).

<!-- typy-expect: accepted -->
```python
from collections.abc import Sequence


class Shape:
    def __init__(self, size: int) -> None:
        self.size = size


class Square(Shape):
    pass


def total(shapes: Sequence[Shape]) -> int:
    return sum([shape.size for shape in reversed(shapes)])


squares = [Square(1), Square(2)]
print(total(squares), total((Square(3), Shape(4))), isinstance(squares, Sequence))
```

## Unions

`A | B` holds a value of either type, such as `int | str`,
`str | bytes`, `list[int] | dict[str, int]` or two classes. `A | B` and
`B | A` are one type, and a member another member takes is dropped:
`Circle | Shape` is `Shape` when `Circle` derives from `Shape`. A union
of objects is held as the object itself; a union with a number, a `bool`
or a tuple among its members is held with a tag that says which member it
holds, so storing an `int` in an `int | str` allocates nothing
(ADR-0027).

A union can be passed, returned, stored in a container, printed, written
with `str`, `repr` and f-strings, given to `type()` and tested for truth.
A variable that holds a union of fixed tuples, such as
`tuple[str] | tuple[str, int]`, is gone over item by item by a loop, a
comprehension, `list`, `sorted`, `sum` and the other builtins that read an
iterable, each item of the union of the members' item types. Indexed with
a literal, such as `value[1]`, it raises `IndexError` when the tuple it
holds is too short, as CPython does; a position outside every member is
E0307.
`isinstance` narrows it, in the branch where the test holds and in the
branch where it fails. A union of classes that share a base has that
base's attributes and methods:

<!-- typy-expect: accepted -->
```python
class Shape:
    def __init__(self, name: str) -> None:
        self.name = name


class Circle(Shape):
    def __init__(self, radius: float) -> None:
        super().__init__("circle")
        self.radius = radius


class Square(Shape):
    def __init__(self, side: float) -> None:
        super().__init__("square")
        self.side = side


def size(value: str | list[int]) -> int:
    if isinstance(value, str):
        return len(value)
    return sum(value)


def measure(shape: Circle | Square) -> str:
    if isinstance(shape, Circle):
        return shape.name + " " + str(shape.radius)
    return shape.name + " " + str(shape.side)


print(size("abc"), size([1, 2]), measure(Square(2.0)))
```

Any other operation on a variable that holds a union, such as a method,
an attribute, an operator, an item or `len`, is checked once for each
member, and the program runs the one for the member the object is. Each
member must allow it, so an error names the member that does not:

<!-- typy-expect: accepted -->
```python
def describe(value: str | bytes) -> str:
    return str(len(value)) + " " + str(value.upper())


def total(values: list[int] | set[int]) -> int:
    return len(values) + sum(values)


print(describe("abc"), describe(b"xy"), total([1, 2]), total({3}))
```

A chain of comparisons, such as `0 < value <= limit`, is checked as its
comparisons joined by `and`, as CPython runs it, each one member by member,
when every operand between two comparisons is a name or a constant.

The results join into one type: `value.upper()` above is a `str | bytes`,
and `value[0]` a `str | int`. A union computed in place, such as
`value * 2`, is used member by member once it is assigned to a variable. A
variable a nested function or a `lambda` captures is used member by member there
too, as `len(data)` of a `Sequence` parameter is. Lists, sets and dicts of
a union compare, hash and write each item as the member it holds, so `1`
and `1.0` are one key, as in CPython. One value assigned to several
targets, as in `a = items[0] = 1`, or unpacked into targets, is held by
each target as its own type, a union or an optional among them (TYP-16). A
truth test whose member classes test themselves with `__len__`, or
differently from their base, is planned for 0.5 (CLS-24).

## Names that keep their value

`Final` from `typing` declares a name that its declaration alone assigns.
`Final[T]` gives it the type `T`, and a bare `Final` gives it the type of
its value. A module or a function declares a `Final` variable, a class
body a `Final` class variable, and `__init__` a `Final` attribute with
`self.name: Final = value`:

<!-- typy-expect: accepted -->
```python
from typing import Final

LIMIT: Final = 10


class Box:
    SIZE: Final[int] = 3

    def __init__(self, width: int) -> None:
        self.width: Final = width


box = Box(LIMIT)
print(Box.SIZE, box.SIZE, box.width)
```

Any other assignment is E0414, also through `global`, an augmented
assignment, a `for` target or `module.NAME = value`. A `Final` without a
value, `Final` in any other annotation, such as a parameter's, and a
`Final` attribute declared anywhere but the body of `__init__` are
E0408. CPython runs such a program without a word, since only a type
checker reads `Final`; TyPy refuses it when it compiles the program:

<!-- typy-expect: rejected E0414 at 6:5 -->
```python
from typing import Final

LIMIT: Final = 10

for step in range(2):
    LIMIT += step
```

## Type aliases

`type Name = annotation` at module level makes `Name` stand for the
annotation in every annotation of the module. As in CPython, the value is
read only when an annotation uses the alias, so it may name a class
defined further down, or another alias:

<!-- typy-expect: accepted -->
```python
type Score = int
type Scores = list[Score]
type Found = Node | None


class Node:
    def __init__(self, value: Score) -> None:
        self.value = value


def best(scores: Scores) -> Score:
    return max(scores)


def first(nodes: list[Node]) -> Found:
    return nodes[0] if nodes else None


print(best([3, 9]), first([]))
```

An alias that names itself, such as `type Tree = list[Tree]`, is E0201;
a recursive type is planned for 1.0 (SMT-14). An alias defined twice, E0414,
and one whose name the module also gives a class, a function or a
variable, E0202, are refused, since an annotation would read one meaning
of the name.

An alias may take type parameters. `Pair[int]` stands for the value with
`int` in place of `T`, and a type parameter of a generic function or
class may be the argument:

<!-- typy-expect: accepted -->
```python
type Pair[T] = tuple[T, T]
type Table[K, V] = dict[K, list[V]]


def swap[T](pair: Pair[T]) -> Pair[T]:
    return (pair[1], pair[0])


counts: Table[str, int] = {"a": [1, 2]}
print(swap((1, 2)), swap(("x", "y")), counts)
```

A generic alias named without one type argument for each parameter, such
as `Pair` or `Pair[int, int]`, is E0408. An alias of another module is
read as its own module wrote it, imported by name, as in
`from shapes import Pair`, or read through its module, as `shapes.Pair[int]`.
A `type` statement inside a function, a class or a block makes its alias
for the statements after it there. A bound or constraints on an alias's
type parameter, as in `type Ordered[T: float] = tuple[T, T]`, are taken as
CPython takes them, which checks no argument against them; each use is
checked as the type the alias stands for (SMT-12).

Read as a value, an alias of the module's top level, or one imported, is
a `typing.TypeAliasType`, as in CPython: it is written as its name, has
`__name__` and `__module__`, and is the same object wherever it is read.

<!-- typy-expect: accepted -->
```python
type Score = int
kinds = [Score]
print(Score, Score.__name__, Score.__module__, type(Score), kinds[0] is Score)
```

As in CPython, calling an alias, or giving it to `isinstance`, is E0401.
Two aliases compare with `is`; `==` between them is E0407, as for module
objects.

An alias's `__value__` is what its `type` statement writes, a class or a
typing value read in the names of the alias's module, and its
`__type_params__` is the tuple of its type parameters, each written by
its name (TYP-18). A generic alias given type arguments is a typing
value, such as `Pair[int]`, and an alias without type parameters given
some is E0401, as CPython raises `TypeError`. An alias a function
defines is a variable of the function, which each run of its `type`
statement gives a new alias; one a class defines is a class variable,
read as `Holder.Inner`.

<!-- typy-expect: accepted -->
```python
type Score = int
type Pair[T] = tuple[T, T]


def make() -> list[str]:
    type Local = list[int]
    return [Local.__name__, str(Local.__value__)]


print(Score.__value__, Pair.__value__, Pair.__type_params__)
print(make(), Pair[int] == Pair[int])
```

CPython 3.15 writes an alias a function or a class defines by its
qualified name, such as `make.<locals>.Local`, and an alias given type
arguments with its module, such as `__main__.Pair[int]`, where older
releases write `Local` and `Pair[int]`; writing these below the floor
3.15 is E0202, as for any typing value. `__value__` and `__type_params__`
are read through the alias's own name, and an alias held in another
variable is E0202 there. An alias a function or a class defines given
type arguments is planned for 1.0 (TYP-22).

## Example

<!-- typy-expect: accepted -->
```python
def find(names: list[str], wanted: str) -> int | None:
    for index, name in enumerate(names):
        if name == wanted:
            return index
    return None


scores: dict[str, list[float]] = {}
scores["ada"] = [9.5, 8.0]
position = find(["ada", "alan"], "alan")
if position is not None:
    print("found at", position + 1)
print(scores, find([], "x"))
```

An optional value must be tested before it is used as its base type:

<!-- typy-expect: rejected E0401 at 2:7 -->
```python
limit: int | None = None
print(limit + 1)
```
