# Standard Python

TyPy adds nothing to Python. It accepts only programs that CPython also
runs, and an accepted program behaves as CPython does.

## What TyPy accepts

| Item | Rule |
| --- | --- |
| Source that every supported CPython version from the program's floor up parses; the floor is 3.12 | STD-01 |
| Programs that run alike under TyPy and CPython, on every input where CPython finishes without an uncaught exception | STD-02 |
| Behaviour the Language Reference or the library documentation defines; `id()` values, hash values and the order of sets of objects are not promised | STD-03 |
| A program that uses a feature TyPy cannot compile with CPython's meaning is refused, never compiled differently | STD-04 |
| Module-level statements run in order, and `__name__` is `"__main__"` | STD-06 |
| No module, function, type, decorator or syntax of TyPy's own | STD-07 |

An uncaught exception ends the program as in CPython: a traceback on
standard error, the last line `ValueError: ...` as CPython writes it, and
exit status 1.

## Features of later releases

TyPy 1.0 gives the typed part of the language. Each other feature of
standard Python has a release, and until then a program that uses it is
refused with E0201, which names the release. A feature comes after 1.0
only when it needs a new way of running code, a new part of the runtime,
or another layout of objects, which waits for 2.0 (ADR-0161):

| Feature | Release |
| --- | --- |
| The `@` operator, `...` as a value, a class named by a string inside an annotation such as `list["Node"]`, and a function defined in a block of a module; complex numbers; classes defined inside functions and the statements of a class body; `__del__`, `__call__`, descriptors and the other special methods; exception groups and `except*`; `from module import *`; `zip`, `enumerate` and `reversed` objects held as values; `unittest` | 1.0 |
| `async` and `await` with `asyncio`; threads running in parallel | 1.1 |
| Classes with several bases; `__getattr__` and attributes added when the program runs; metaclasses and `type()` with three arguments; `globals()`, `locals()` and `vars()`; code without annotations | 2.0 |

`eval` and `exec` of text built when the program runs, and extension
modules built against CPython's C API, such as NumPy, stay refused until
TyPy decides how to give them, by 2.0.

## Example

<!-- typy-expect: accepted -->
```python
def main() -> None:
    total = 0
    for value in range(1, 11):
        total += value * value
    print("sum of squares:", total)


if __name__ == "__main__":
    main()
```

A feature TyPy cannot compile with CPython's meaning is refused with
E0202, never compiled differently. Here `eval` runs text the compiler
never sees:

<!-- typy-expect: rejected E0202 at 1:7 -->
```python
print(eval("1 + 2"))
```

A feature of a later release is refused with E0201, which names the
release. Here a function is defined inside a block of the module, which
1.0 gives (FUN-20):

<!-- typy-expect: rejected E0201 at 2:5 -->
```python
if True:
    def helper() -> None:
        pass
```
