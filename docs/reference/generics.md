# Generics

A generic function or class takes a type parameter list, as PEP 695
writes it: `def first[T](items: list[T]) -> T` or `class Box[T]:`. TyPy
compiles one copy of the function, or of the class, for each set of types
the program uses it with, so a generic call costs what a call written for
those types costs (GEN-01 to GEN-03, ADR-0023, ADR-0028).

## What TyPy accepts

| Item | Rule |
| --- | --- |
| `def name[T, U](...)`: a generic function at module level | GEN-01 |
| `def name[T](...)` inside a function: a nested generic function | FUN-18 |
| `def name[T](self, ...)`: a method with type parameters, also a static method | GEN-01 |
| `class Name(Protocol):`, satisfied by any class with its members | GEN-04 |
| `class Name[T]:`, a generic class, and `Name[int]` in annotations and calls | GEN-01 |
| `x: Name[int] = Name()`, a call that makes the copy declared | GEN-19 |
| `class Name[T](Base):`, a generic class with a base of the program | GEN-08 |
| `class Sub(Name[int]):` and `class Sub[T](Name[T]):`, a class derived from a copy | GEN-08 |
| `isinstance(x, Name)` and `case Name(...)` with a generic class | GEN-14 |
| `class Name[T](Exception):`, a generic exception class | GEN-12 |
| A protocol as the type of a variable, an attribute, a result or an item | GEN-10 |
| Properties, static and class methods, class variables and defaults of a protocol | GEN-17 |
| `class Name(Proto):`, a class derived from a protocol | GEN-17 |
| A value of a built-in type that has a protocol's members, held as the protocol | GEN-17 |
| `[T: Bound]`, a bound, and `[T: (A, B)]`, constraints | GEN-02 |
| One compiled copy for each set of type arguments, with no type at run time | GEN-03 |
| A generic function or class of another module, by name or through the module | GEN-07 |
| `[*Ts]`, a type variable tuple, and `[**P]`, a parameter specification | GEN-06 |
| `[T = int]`, a default of a type parameter, from the Python floor 3.13 | GEN-06 |

## Generic functions

A call gives the type parameters their types from its arguments, as type
checkers do. Two arguments that give one parameter different types give
it their union:

<!-- typy-expect: accepted -->
```python
def first[T](items: list[T]) -> T:
    return items[0]


def pair[K, V](key: K, value: V) -> tuple[K, V]:
    return (key, value)


def repeat[T](value: T, times: int) -> list[T]:
    result: list[T] = []
    for _ in range(times):
        result.append(value)
    return result


print(first([1, 2]), first(["a"]), pair("a", 1), repeat("x", 3))
```

The body is checked once, before any call, with each type parameter as a
type of its own that offers only what every type offers: it can be
passed, returned, stored, compared with `==` and printed. A method or an
operator on it is E0412 or E0401, since some type it may stand for has
none:

<!-- typy-expect: rejected E0401 at 2:12 -->
```python
def twice[T](value: T) -> T:
    return value + value
```

A comparison, `<`, `<=`, `>`, `>=`, `==` or `!=`, also through `sorted`,
`min`, `max` and a sort key, is left to the copies (GEN-18, ADR-0120):
each copy compares its values as its types do, and a copy whose types do
not order, such as one of `dict`s, is E0407 at the comparison:

<!-- typy-expect: accepted -->
```python
def first_over[T](items: list[T], limit: T) -> int:
    for index, item in enumerate(items):
        if limit < item:
            return index
    return len(items)


print(first_over([1, 5, 9], 4), first_over([(1, "a"), (2, "b")], (1, "z")))
```

A `lambda`, or a built-in function such as `len`, given for a `Callable`
whose result is a type parameter is read after the other arguments,
with the parameter types they give, and its result gives the rest
(ADR-0139):

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable


def mapped[T, R](items: list[T], change: Callable[[T], R]) -> list[R]:
    return [change(item) for item in items]


sizes = mapped(["a", "bb"], len)
print(sum(sizes), mapped([1, 2], lambda number: str(number * 2)))
```

A parameter that no argument gives, such as the `T` of
`def empty[T]() -> list[T]`, is E0404.

## Bounds and constraints

A bound, `[S: Shape]`, makes the parameter offer what its bound offers,
and each call checks that its argument is one. Constraints,
`[N: (int, float)]`, make the parameter one of the listed types: the body
is checked once for each, and a call gives the first that takes its
argument:

<!-- typy-expect: accepted -->
```python
class Shape:
    def area(self) -> float:
        return 1.0


class Square(Shape):
    def __init__(self, side: float) -> None:
        self.side = side

    def area(self) -> float:
        return self.side * self.side


def largest[S: Shape](shapes: list[S]) -> S:
    best = shapes[0]
    for shape in shapes:
        if shape.area() > best.area():
            best = shape
    return best


def doubled[N: (int, float)](value: N) -> N:
    return value + value


print(largest([Square(1.0), Square(3.0)]).side, doubled(3), doubled(1.5))
```

A call whose argument is outside the bound or the constraints is E0404.
A function that calls itself with a larger type each time, as
`f(x)` calling `f([x])`, would need copies without end; past 64 copies
inside one another it is E0428.

## Nested generic functions

A function nested in another may have type parameters of its own. It
reads the variables around it as any nested function does, and each call
by name runs the copy for the types its arguments give (FUN-18,
ADR-0081). Each run of its `def` makes one function object, which every
copy shares:

<!-- typy-expect: accepted -->
```python
def describe(prefix: str) -> list[str]:
    def tagged[T](value: T) -> tuple[str, T]:
        return (prefix, value)

    def depth[T](value: T, count: int) -> int:
        if count == 0:
            return 0
        return 1 + depth(value, count - 1)

    return [str(tagged(1)), str(tagged("a")), str(depth(2.5, 3))]


print(describe("#"))
```

Its body is checked as a generic function's is, and its bounds and
constraints work the same way. Since it is a copy for each set of types,
it has no one value: reading it other than to call it, such as
`held = tagged`, is E0202.

## Generic classes

A generic class's type parameters type its attributes and methods. A call
takes the types from the arguments of `__init__`, as a generic function's
call does, or from the class's type arguments, `Box[str]("a")`. An
annotation names the class with its type arguments, `Box[int]`; the bare
name is E0408 outside the class's own body:

<!-- typy-expect: accepted -->
```python
class Node[T]:
    def __init__(self, value: T, next: "Node[T] | None") -> None:
        self.value = value
        self.next = next

    def values(self) -> list[T]:
        found: list[T] = [self.value]
        rest = self.next
        if rest is not None:
            found.extend(rest.values())
        return found


def first[T](node: Node[T]) -> T:
    return node.value


chain = Node(1, Node(2, None))
words = Node[str]("a", None)
print(chain.values(), first(words))
print(type(chain) is Node, isinstance(words, Node))
```

Where a copy of the class is declared, a call makes that copy, as mypy
and pyright read it, so the arguments need not give every type
parameter. A call whose argument the declared copy does not take is
E0404 at the argument (GEN-19, ADR-0144):

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable


class Table[K, V]:
    def __init__(self, make: Callable[[], V]) -> None:
        self.make = make
        self.rows: dict[K, V] = {}

    def row(self, key: K) -> V:
        if key not in self.rows:
            self.rows[key] = self.make()
        return self.rows[key]


groups: Table[str, list[int]] = Table(list)
groups.row("a").append(1)
print(groups.rows)
```

Each copy, such as `Node[int]`, is a class of its own, which holds an
`int` in place, and it answers as the generic class: `type(chain)` is
`Node`, `isinstance(words, Node)` holds and `__name__` is `"Node"`, as in
CPython. A generic dataclass gets its methods for each copy.
A class variable or a default the class body gives belongs to the
generic class, so every copy shares it, as every instance shares it in
CPython: `Counter.made += 1` in `Counter[int]` and in `Counter[str]`
counts in one variable. A default whose annotation names a type
parameter, such as `last: T | None = None`, is shared too, and each
instance holds it as the type of its own copy until it assigns the
attribute (GEN-11, ADR-0132). Since every copy shares it, it is a
constant of the declared type; a list or another object there, which
CPython would share among the instances of every type, is E0408, and so
is a `ClassVar` that names a type parameter, as PEP 526 has it. Declare
such an attribute without a value and assign it in `__init__`.
A static method that names none of the class's type parameters is the
same for every copy and is compiled once. Another static or class
method called through the class takes the types from its arguments,
`Box.wrap("a")`, or from the class's type arguments, `Box[int].make(3)`;
when neither gives them, the call is E0404.
`isinstance(x, Node[int])` is refused, as CPython raises `TypeError` for
it.

When `__init__` has overloads, a call takes the first that takes its
arguments, and the class's types come from that overload's parameters,
solved with the overload's own type parameters, so a `lambda` typed by
the class's parameter reads the argument that gives it (TYP-35). An
overload whose `self` names a copy of the class makes that copy, as
typeshed types `itertools.product` and `count()` (ADR-0141):

<!-- typy-expect: accepted -->
```python
from typing import Any, overload


class Pairs[T]:
    @overload
    def __init__[A](self: "Pairs[tuple[A]]", first: list[A], /) -> None:
        ...
    @overload
    def __init__[A, B](
        self: "Pairs[tuple[A, B]]", first: list[A], second: list[B], /
    ) -> None: ...
    def __init__(self, *lists: Any) -> None:
        self.count = len(lists)


class Counter[N]:
    @overload
    def __init__(self: "Counter[int]") -> None: ...
    @overload
    def __init__(self, start: N) -> None: ...
    def __init__(self, start: Any = 0) -> None:
        self.start = start


two: Pairs[tuple[int, str]] = Pairs([1], ["x"])
print(two.count, Counter().start + 1, Counter("a").start.upper())
```

Only an overload of `__init__` names a copy of its class with `self`; in
another method, `self` is the class, or it is E0404.

## Generic classes with a base

A generic class may derive from a class of the program, and every copy
then derives from it: a `Box[int]` is a `Base`, takes `Base`'s methods
and may be passed where a `Base` is expected (GEN-08, ADR-0040):

<!-- typy-expect: accepted -->
```python
class Base:
    def __init__(self, name: str) -> None:
        self.name = name

    def describe(self) -> str:
        return self.name + " holds " + self.held()

    def held(self) -> str:
        return "nothing"


class Box[T](Base):
    def __init__(self, item: T) -> None:
        super().__init__("box")
        self.item = item

    def held(self) -> str:
        return str(self.item)


def show(thing: Base) -> str:
    return thing.describe()


print(show(Box(1)), show(Box("a")), isinstance(Box(2.5), Base))
```

A method that overrides one of the base is checked with the type
parameters as they are: `def held(self) -> T` would not fit a base
method that returns `str`, E0404, as type checkers report.
`isinstance(x, Box)` on a variable whose type is `Base` keeps that type,
since which copy the object belongs to is known only when the program
runs; narrowing it is planned for 0.13 (GEN-14), and so are the
comparison methods of a generic dataclass derived from a dataclass,
which need it. Pass `eq=False` to such a dataclass, or derive it from a
class that is not a dataclass.

## Classes derived from a generic class

A class may derive from a copy of a generic class, which names its type
arguments: `class IntBox(Box[int])` holds an `int` in place and is a
`Box[int]`. A generic class may derive from a copy for its own type
parameters, `class Pair[T](Box[T])`, and each of its copies then derives
from the matching copy, `Pair[str]` from `Box[str]` (GEN-08, ADR-0040):

<!-- typy-expect: accepted -->
```python
class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def get(self) -> T:
        return self.item


class IntBox(Box[int]):
    def get(self) -> int:
        return super().get() * 10


class Pair[T](Box[T]):
    def __init__(self, item: T, other: T) -> None:
        super().__init__(item)
        self.other = other

    def both(self) -> tuple[T, T]:
        return (self.get(), self.other)


def read(box: Box[int]) -> int:
    return box.get()


print(read(IntBox(3)), read(Pair(1, 2)), Pair("a", "b").both())
print(isinstance(IntBox(1), Box), type(Pair(1, 2)) is Pair)
```

An override takes the copy's types: `def get(self) -> str` in `IntBox`
is E0404, since `Box[int].get` returns an `int`. The bare name of a
generic class as a base, `class Sub(Box)`, is E0408, as in annotations.
A class derived from a copy inherits the generic class's class methods,
the type parameters standing for the copy's arguments and `cls` for the
class the method is called through, so `IntBox.make(4)` makes an
`IntBox`, as in CPython (GEN-15). A dataclass derived from a copy of a
generic dataclass, such as `class Named(Pair[str, int])`, takes its
fields with the copy's arguments in their types, and its generated
methods compare what the copy's compare:

<!-- typy-expect: accepted -->
```python
from dataclasses import dataclass


@dataclass
class Pair[K, V]:
    key: K
    value: V


@dataclass
class Named(Pair[str, int]):
    note: str = "none"


print(Named("a", 1), Named("a", 1) == Named("a", 1))
```

## Testing for a generic class

`isinstance(x, Box)` and a class pattern `case Box(...):` with a generic
class narrow `x` to some copy of `Box`, written `Box[Any]` (GEN-14,
ADR-0135). A member not typed by a type parameter keeps its type, and one
typed by one is an `Any` value, whose operations are bound when the
program runs:

<!-- typy-expect: accepted -->
```python
class Box[T]:
    def __init__(self, item: T, count: int) -> None:
        self.item = item
        self.count = count


def describe(value: object) -> str:
    if isinstance(value, Box):
        return f"{value.item} x{value.count + 1}"
    return "other"


print(describe(Box("a", 1)), describe(Box(2.5, 2)), describe(3))
```

A method with type parameters of its own, and a static method, are
refused through such a value, since the copy a call needs depends on the
copy the value is of.

## Generic exception classes

A generic class may derive from an exception class. Each copy is an
exception class, and `except Failure as error:` binds some copy of
`Failure`, as `isinstance` does (GEN-12, ADR-0136):

<!-- typy-expect: accepted -->
```python
class Failure[T](Exception):
    def __init__(self, detail: T, code: int) -> None:
        super().__init__("failed")
        self.detail = detail
        self.code = code


for value in [1, 2]:
    try:
        if value == 1:
            raise Failure("text", 3)
        raise Failure(2.5, 4)
    except Failure as error:
        print(error.detail, error.code + 1, error.args)
```

A copy is raised by the arguments of its `__init__`, which give its type
parameters, or named with its type arguments, `Failure[int](7, 1)`.

## Generic methods

A method of a class that is not generic may take type parameters of its
own. A call gives them their types from the arguments after `self`, as
for a function, and runs the copy for those types:

<!-- typy-expect: accepted -->
```python
class Store:
    def __init__(self, name: str) -> None:
        self.name = name

    def pair[T](self, value: T) -> tuple[str, T]:
        return (self.name, value)

    @staticmethod
    def wrap[T](value: T) -> list[T]:
        return [value]


store = Store("main")
print(store.pair(1), store.pair("a"), Store.wrap(2.5))
```

A generic method may override one with as many type parameters, and a
call through the base runs the copy of the object's class's method for
the same type arguments, as CPython runs the override (GEN-09):

<!-- typy-expect: accepted -->
```python
class Visitor:
    def visit[T](self, value: T) -> list[T]:
        return [value]


class Doubler(Visitor):
    def visit[T](self, value: T) -> list[T]:
        return super().visit(value) + [value]


def run(visitor: Visitor) -> None:
    print(visitor.visit(1), visitor.visit("a"))


run(Visitor())
run(Doubler())
```

A generic method may also override a method without type parameters,
and a method may override a generic one with another number of type
parameters, or none, in a generic class or not (GEN-16). For each copy
of the base's method a call through the base needs, the override takes
the types the copy's signature gives its own type parameters, or their
defaults, and must fit the copy as any override fits its base (CLS-04).

<!-- typy-expect: accepted -->
```python
class Base:
    def pick[T](self, item: T) -> T:
        return item


class Plain(Base):
    def pick(self, item: int) -> int:
        return item + 1


def use(base: Base) -> int:
    return base.pick(3)


print(use(Base()), use(Plain()))
```

A call `base.pick("a")` would be E0404 at `Plain.pick`, which takes an
`int` where CPython would pass it the `str`.

A method of a generic class may take type parameters of its own. A call
takes the class's from the instance's copy and solves the method's own
from the arguments: `Box(1).paired("a")` runs the copy of `paired` for
`int` and `str`. A static method that names none of the class's type
parameters is generic over its own alone, so `Box.both(1, 2)` needs no
type argument of `Box` (GEN-09).

A class method may take type parameters of its own, and so may one
whose parameter names a protocol: `Registry.make("r", 1.5)` runs the
copy for a `float`, and a class derived from `Registry` gets copies of
its own, as for any class method (GEN-09). It may be called through an
instance too: the call runs the copy of the object's own class, which
`cls` is (GEN-16).

A special method may take type parameters. An operator, a subscript and
`in` call the copy for the types of the values they pass, so
`R(1) + "a"` and `R(2) + 3` run two copies of `__add__[U]`. A property,
and a special method no operator passes a value to, such as `__len__`
or `__str__`, is called with nothing that gives its type parameters, so
each takes its default, which Python 3.13 and later accept: a property
`def empty[T = int](self) -> list[T]` gives a `list[int]`. One without
a default is E0404 (GEN-16).

## Generics of other modules

A generic function or class of another module is used as one of the
module's own: imported by name, `from tools import first, Box`, or
through the module, `tools.first([1])` and `tools.Box[int]`. Its copies
are made from its source and read the names of the module that defines
it, so a copy may call that module's functions, including those whose
names start with an underscore, and read its variables (GEN-07). A type
argument outside a bound or the constraints is reported at the call, in
the module that makes it.

## Protocols

A protocol lists the methods and attributes a class needs, and any class
that has them satisfies it, without naming it. A parameter whose type is
a protocol stands for each such class: TyPy compiles the function once
for each class it is called with, as if it had a type parameter bounded
by the protocol:

<!-- typy-expect: accepted -->
```python
from typing import Protocol


class Shape(Protocol):
    sides: int

    def area(self) -> float: ...


class Square:
    def __init__(self, side: float) -> None:
        self.side = side
        self.sides = 4

    def area(self) -> float:
        return self.side * self.side


class Triangle:
    def __init__(self) -> None:
        self.sides = 3

    def area(self) -> float:
        return 0.5


def describe(shape: Shape) -> str:
    return f"{shape.sides} sides, area {shape.area()}"


def total(shapes: list[Shape]) -> float:
    return sum([shape.area() for shape in shapes], 0.0)


mixed: list[Square | Triangle] = [Square(2.0), Triangle()]
print(describe(Square(1.0)), describe(Triangle()), total(mixed))
```

A class satisfies a protocol when it has each method, taking the same
parameters by name with types that accept the protocol's, a default
where the protocol's method has one, and then only parameters with
defaults, and returning a type the protocol's accepts; and each
attribute with the same type. A call with a class that falls short is
E0404, and the message names the member. A protocol's methods are
usually written with the body `...`.

A variable keeps the type the function's body gives it in every class the
function is compiled for. A method read as a value through a protocol
parameter, as in `measure = shape.area`, takes the protocol's parameters,
so `measure(2)` calls a class's `area` that also takes a parameter with a
default, as CPython does. The same holds for a type parameter bounded by
a class whose subclass overrides the method.

A protocol may also have properties, satisfied by an attribute or a
property of the class, with a setter when the protocol's property has
one; static methods, class methods and class variables, satisfied by
members of the same kind; and attributes with defaults. It may name
itself in its methods' signatures, as in `def joined(self, other:
"Node") -> "Node"` (GEN-17).

A value of a built-in type satisfies a protocol whose members it has,
as type checkers read typeshed: `"abc"` satisfies a protocol with
`def upper(self) -> str`, and `[1, 2]` one with `def __len__(self) ->
int`, a special method being checked through its operator or built-in
function (GEN-17):

<!-- typy-expect: accepted -->
```python
from typing import Protocol


class HasLen(Protocol):
    def __len__(self) -> int: ...


def size(item: HasLen) -> int:
    return len(item)


print(size("abc"), size([1, 2]), size({"a": 1}))
```

A built-in value does not satisfy a protocol with attributes, static
methods, class methods or class variables, and `x: HasLen = 5` is
E0402, whose help names the member.

## Classes derived from a protocol

A class may name a protocol as its base. It inherits the protocol's
methods that have bodies of their own and its defaults, and defines each
member whose body is `...`, `pass`, a docstring or `raise
NotImplementedError`, as PEP 544 type checkers read it (GEN-17,
ADR-0134):

<!-- typy-expect: accepted -->
```python
from typing import Protocol


class Greeter(Protocol):
    name: str

    def greeting(self) -> str:
        return "hello " + self.name

    def label(self) -> str: ...


class Plain(Greeter):
    def __init__(self, name: str) -> None:
        self.name = name

    def label(self) -> str:
        return self.greeting().upper()


print(Plain("ann").label())
```

Making an instance of a derived class that leaves out a member whose
body is `...` is E0404, as type checkers refuse it, though CPython
makes the instance and the member returns `None`.

A protocol has no instances: calling it is E0401, and so is
`isinstance` with a protocol, which raises `TypeError` in CPython
(GEN-05).

## Generic protocols

A protocol may take type parameters, as `class Getter[T](Protocol):`,
and a class satisfies a copy of it, such as `Getter[int]`, when its
members fit the protocol's with the type arguments in place (GEN-13). A
call solves a generic protocol's type arguments from the members of the
class it is given:

<!-- typy-expect: accepted -->
```python
from typing import Protocol


class Getter[T](Protocol):
    def get(self) -> T: ...


class Box:
    def __init__(self, value: int) -> None:
        self.value = value

    def get(self) -> int:
        return self.value


def fetch[T](source: Getter[T]) -> T:
    return source.get()


held: Getter[int] = Box(2)
print(fetch(Box(3)) + 1, held.get())
```

A class that lacks a member of the protocol gives none of its type
arguments, so such a call is E0404.

## Protocol values

A protocol is also the type of a variable, an attribute, a result or a
container item. Such a value holds an instance of any class of the
program that satisfies the protocol, and a call of one of its methods,
or a read of one of its attributes, runs the method or reads the
attribute of the object's class, as in CPython (GEN-10, ADR-0041):

<!-- typy-expect: accepted -->
```python
from typing import Protocol


class Shape(Protocol):
    name: str

    def area(self) -> float: ...


class Circle:
    def __init__(self, radius: float) -> None:
        self.name = "circle"
        self.radius = radius

    def area(self) -> float:
        return 3.0 * self.radius * self.radius


class Square:
    def __init__(self, side: float) -> None:
        self.name = "square"
        self.side = side

    def area(self) -> float:
        return self.side * self.side


def largest(shapes: list[Shape]) -> Shape:
    best = shapes[0]
    for shape in shapes:
        if shape.area() > best.area():
            best = shape
    return best


shapes: list[Shape] = [Circle(1.0), Square(2.0)]
print(largest(shapes).name, [shape.area() for shape in shapes])
```

A parameter of `__init__`, of another special method or of a property
that names a protocol takes such values too, since the method has one
body. `==`, `print`, `len` and the other operations a protocol value
meets reach the object's class. A value of a class that lacks a member
of the protocol, or has it with another type, is refused where it would
be held, and the message names the member.

An attribute or a property with a setter is assigned through a protocol
value, also by an augmented assignment, and a static method, a class
method or a class variable is reached through it, each of the object's
class. A protocol value may hold a built-in value too, beside instances
of classes; its members are then reached through the value's type, as
those of an `Any` value are (GEN-17, ADR-0134).

## Type variable tuples

`*Ts` stands for any number of types (GEN-06, ADR-0131): those of the
arguments `*args: *Ts` takes, the items of a tuple around other items,
as in `tuple[int, *Ts]`, and the parameters of a `Callable`. Each set of
types makes one copy, in which `args` is a tuple of exactly those types:

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable


def apply[*Ts, R](function: Callable[[*Ts], R], *args: *Ts) -> R:
    return function(*args)


def rest[T, *Ts](values: tuple[T, *Ts]) -> tuple[*Ts]:
    return values[1:]


def describe(number: int, text: str) -> str:
    return f"{number}:{text}"


print(apply(describe, 3, "x"), rest((1, "b", 2.5)))
```

A class over `*Ts` is named with the types, as `Record[int, str]`, with
`Record[()]` for none, or with `*Ts` of the function around it, as
`Record[int, *Ts]`. `Ts` written alone, where one type is meant, is
E0408.

## Parameter specifications

`**P` stands for the parameters of a function, with their names, how a
call passes each and their defaults (GEN-06, ADR-0131). A function that
passes on `*args: P.args, **kwargs: P.kwargs`, and a decorator that
returns `Callable[P, R]`, keep the signature of the function they are
given, so a call still names its keywords and leaves out its defaults.
`Concatenate[A, P]` puts parameters before those of `P`:

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> R:
        print("calling")
        return function(*args, **kwargs)

    return inner


@logged
def greet(name: str, punctuation: str = "!") -> str:
    return f"hello {name}{punctuation}"


print(greet("ada"), greet(name="bob", punctuation="?"))
```

Each signature makes one copy, which takes the parameters of `P` as its
own. A generic body reads `args` and `kwargs` only to pass them on
together, as PEP 612 allows. Read as values, such as `len(args)`, they
are E0201, planned for 1.0 (GEN-20): a copy takes each argument as a
parameter of its own and does not keep how the caller passed it, which
CPython's tuple and dict show. A function that takes `*args` or `**kwargs`
given for `P` is planned for 1.0 (EXP-21), and so is `P` written alone,
which is E0408.

## Defaults of type parameters

From the Python floor 3.13, a type parameter may have a default, as PEP
696 writes it (GEN-06): in `def first[T = int](values: list[T] | None =
None) -> T | None`, the call `first()` gives `T` the type `int`. A
default may name a type parameter before it, as in `[A, B = A]`. A
generic class whose type parameters all have defaults may be named
without type arguments, so after `class Box[T = str]:` the annotation
`box: Box` means `Box[str]`. Below the floor 3.13 the syntax is E0103, as
CPython's parser reports it.

## Refused and planned

`TypeVar` and `Generic` from `typing` are E0201, planned for 0.14
(GEN-21); until then, a type parameter list replaces them (GEN-01). A
generic type alias, `type Pair[T] = tuple[T, T]`, is described with the
other [type aliases](types.md#type-aliases).
A type parameter of a property, or of a special method no operator
passes a value to, without a default is E0404 (GEN-16).
