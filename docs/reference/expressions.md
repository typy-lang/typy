# Expressions

Operators give Python's results, and operands are evaluated in Python's
order.

## What TyPy accepts

| Item | Rule |
| --- | --- |
| Evaluation in the order the Language Reference defines | EXP-01 |
| `+`, `-`, `*`, `/`, `//`, `%` and `**` with Python's results for `int` and `float` | EXP-02 |
| `ZeroDivisionError` for division and modulo by zero | EXP-03 |
| `x ** y` when CPython's result has one type TyPy represents | EXP-04 |
| Shifts and bitwise operators on `int` | EXP-05 |
| Comparisons between values of one type and between `int` and `float`, chained | EXP-06 |
| `in` and `not in` on `str`, `bytes`, `list`, `tuple`, `dict` and `set` | EXP-07 |
| `is` and `is not` when one side is `None`, both are `bool` or `bool \| None`, or both are instances or type objects | EXP-08 |
| `and` and `or` with operands of one type, and of any types in a condition or under `not`; see [Conditions](#conditions) | EXP-09 |
| Truth tests of numbers, strings, containers, optional values and instances | EXP-10 |
| `x if c else y` with branches of one type, or of the type declared where it goes, such as `[]` for a `list[int]` or two members of a union | EXP-11 |
| List, set and dict comprehensions, each with its own scope | EXP-12 |
| `*iterable` and `**mapping` as comprehension elements, from the Python floor 3.15 | EXP-23 |
| `*iterable` in list, set and tuple displays and `**dict` in dict displays | EXP-17 |
| Assignment expressions `name := value`, as CPython scopes them | EXP-13 |
| `lambda` where a `Callable` is expected | EXP-14 |
| Generator expressions, whose first iterable runs where they run and the rest lazily | EXP-15 |
| Positional, keyword and default arguments | EXP-16 |

An assignment expression `name := value` assigns the variable and gives
the value, as an assignment does (EXP-13). Inside a comprehension it
assigns the variable of the function or module around it. A test of
`(name := value) is not None` narrows `name`, as a test of the variable
does. CPython's syntax errors are E0103: rebinding a name the
comprehension binds, `:=` in a comprehension's source, and `__debug__`
as the name.

From the Python floor 3.15, a comprehension element may unpack, as PEP
798 defines it (EXP-23): `[*row for row in rows]` and
`{*row for row in rows}` put each item of each `row` in the result,
`(*row for row in rows)` gives each item, and
`{**table for table in tables}` puts each key and value of each `table`
in the dict, a later one replacing an earlier one. Each reads as one more
`for` clause over the unpacked value. Below that floor it is CPython's
syntax error, E0103.

<!-- typy-expect: accepted -->
```python
def lookup(table: dict[str, int], key: str) -> int:
    if (found := table.get(key)) is not None:
        return found + 1
    return -1


print(lookup({"a": 1}, "a"), lookup({"a": 1}, "b"))
```

A `lambda` is a function of one expression, made each time the
expression runs, as in CPython. Its parameters have no annotations, so
they take their types, by position, from the `Callable` its context
expects: an annotated variable, a parameter, a function's result, an
item of a typed list, tuple or dict, either branch of a conditional, or the
`key` of `sorted`, `list.sort`, `min` and `max`, which passes each item.
Its result takes the expected type, or the type of its body where no
context gives one. A `lambda` reads the variables around it as a nested
function does, so the ones made in a loop or a comprehension read the
last value of its variable:

<!-- typy-expect: accepted -->
```python
from typing import Callable


def adder(step: int) -> Callable[[int], int]:
    return lambda value: value + step


double: Callable[[int], int] = lambda x: x * 2
made = [lambda: i for i in range(3)]
words = ["pear", "fig", "banana"]
print(adder(10)(5), double(21), [each() for each in made])
print(sorted(words, key=lambda word: (len(word), word)))
```

A parameter past those the `Callable` passes, or one taken by keyword
only, takes its default, as in `lambda value, by=3: value * by` where a
`Callable[[int], int]` is expected, and `*values` takes the arguments past
the other parameters, which have one type (FUN-19). A `lambda` with a
parameter where no `Callable` is expected, or with one past those the
`Callable` passes that has no default, is E0203; so is `**kwargs`, which a
`Callable` never fills, and `*args` where the `Callable` passes nothing
past the other parameters. Define the function with `def` instead. A
keyword-only parameter without a default is E0202, since a `Callable`
passes every argument by position, and `*args` whose arguments have two
types is E0409. A `lambda` that reads a
variable assigned no type yet where it stands is E0306, since its body is
checked there. A `lambda` inside a generic function is checked, and made,
in each copy of the function, with the copy's types (FUN-10). A `lambda`
stored in a variable that it calls, such as a
recursive one inside a function, holds itself through the variable's
cell: a reference cycle that cycle collection frees in 1.0 (MEM-06).

## Conditions

`and` and `or` give one of their operands, so where the result is a
value they take operands of one type (EXP-09). Where only the result's
truth is read, in the test of an `if`, an `elif`, a `while`, an
`assert`, a conditional expression or a comprehension's `if`, or under
`not`, the operands may be of any types whose truth can be tested: each
is tested in turn, and the first that decides stops the test, as in
CPython. A test of an optional operand narrows it for the operands after
it and for the branch it guards:

<!-- typy-expect: accepted -->
```python
def first_word(text: str | None, words: list[str]) -> str:
    if text and words and text in words:
        return text.upper()
    return "none"


print(first_word("a", ["a"]), first_word(None, []))
```

Written as a value, `found = text and words` is E0303; test the operands
with `if` instead.

## Generator expressions

A generator expression, `(element for target in source if condition)`,
makes a generator of type `Generator[Y, None, None]`, which every
function that takes an iterable accepts. As in CPython, the first
iterable runs where the expression runs, and the conditions, the element
and any later iterable run as the generator runs, one item at a time:

<!-- typy-expect: accepted -->
```python
def numbers() -> list[int]:
    print("the first iterable runs now")
    return [1, 2, 3, 4]


evens = (value * 10 for value in numbers() if value % 2 == 0)
print("made")
print(sum(evens), max(len(word) for word in ["a", "abc"]))
print(",".join(str(value) for value in range(3)))
```

The item type is that of the element, or the item type of the iterable
or iterator the context expects, such as `Iterator[int | None]`. A
generator expression reads the variables around it as a nested function
does, so one assigned again after it is read with its later value. One
first assigned after it is E0306, as for a `lambda`, since its body is
checked where it stands (TYP-12). An assignment expression inside one is
planned for 1.0 (EXP-18). One inside
a generic function is made in each copy of the function (FUN-10).

## Unpacking in displays

A list, set or tuple display takes each value of an iterable written
`*iterable`, and a dict display each entry of a dict written `**dict`, in
order, so a later entry replaces an earlier one with the same key:

<!-- typy-expect: accepted -->
```python
low = [1, 2]
high = (3, 4)
defaults = {"color": "red", "size": "small"}
print([*low, *high, 5], (*low, 6), {*low, *high})
print({**defaults, "size": "large"})
```

The values unpacked must have the type of the display's other items, or
be held alike, such as `int` values in a `list[int | None]`, E0409. A
tuple display with `*` is a `tuple[T, ...]`, unless each value it unpacks
is a tuple of a fixed number of items: then it is such a tuple too, with
their items in their places, as mypy types it. Each tuple unpacked is
evaluated once:

<!-- typy-expect: accepted -->
```python
pair = (1, "a")
row = ("x", *pair, 2.5)
print(row, row[1] + 1, row[3] * 2)
```

For unpacking in a call, see
[Unpacking in a call](functions.md#unpacking-in-a-call).

## Example

<!-- typy-expect: accepted -->
```python
def scale(value: float, factor: float = 2.0) -> float:
    return value * factor


numbers = [5, -3, 8, 0]
evens = [n for n in numbers if n % 2 == 0]
squares = {n: n * n for n in numbers if n > 0}
print(7 // -2, 7 % -2, 2 ** 10, 1 < 2 <= 3, 10 / 4, -8 >> 1)
print(evens, squares, 8 in numbers, scale(1.5), scale(factor=3.0, value=2.0))
print("big" if max(numbers) > 5 else "small", "" or "default")
```

`**` is refused when CPython's result could have another type, such as a
`float` for a negative exponent; `int ** int` of any exponent, typed
`int | float`, is planned for 0.14 (EXP-27):

<!-- typy-expect: rejected E0302 at 3:15 -->
```python
base = 2
exponent = -1
print(base ** exponent)
```
