# Lexical structure

TyPy reads source as the Python Language Reference defines it.

## What TyPy accepts

| Item | Rule |
| --- | --- |
| UTF-8 source files with the `.py` extension | LEX-01 |
| Comments, line joining and indentation as in Python | LEX-02 |
| Integer literals in decimal, `0x`, `0o` and `0b` forms, with `_` separators | LEX-03 |
| Every form of floating-point literal | LEX-04 |
| String literals with every quote style, the `r` prefix and concatenation | LEX-05 |
| Bytes literals, such as `b"\x00\xff"` | LEX-06 |
| f-strings with `!s`, `!r` and `!a`, `{x = }`, nested fields and every format specification of `int`, `float`, `bool` and `str` | LEX-07 |
| A source file over 16 MiB is refused before it is read | LEX-09 |
| Template strings, such as `t"hi {name}"`, from the Python floor 3.14; see [Template strings](#template-strings) | LEX-12 |

Imaginary literals such as `2j` are refused, because TyPy has no `complex`
type (LEX-08).

## Example

<!-- typy-expect: accepted -->
```python
mask = 0b1010_1010
big = 1_000_000
ratio = 6.02e23
raw = r"C:\temp"
data = b"\x00\x7f"
name = "TyPy"
print(f"{name!r:>8} {mask:#x} {big:,} {ratio:.3e} {raw} {data} {len(data)}")
print(f"{big = }", f"{3.14159:{8}.{2}f}|", "con" "cat")
```

<!-- typy-expect: rejected E0104 at 1:5 -->
```python
z = 2j
```

## Template strings

A template string, `t"..."`, makes a `string.templatelib.Template`, as in
CPython 3.14 (LEX-12, ADR-0160). Its `strings` hold the literal text and
its `interpolations` one `Interpolation` for each field, with the field's
value, the text of its expression, its conversion and its format
specification. A loop over the template gives its strings and
interpolations in order, and `+` joins two templates. A value is an
`object`, so you test its type before you use it as one:

<!-- typy-python: 3.14 -->
<!-- typy-expect: accepted -->
```python
from string.templatelib import Interpolation


def shout(parts: list[str | Interpolation]) -> str:
    text = ""
    for part in parts:
        if isinstance(part, str):
            text += part
            continue
        value = part.value
        if isinstance(value, str):
            text += value.upper()
    return text


name = "ada"
greeting = t"Hi {name}!"
print(greeting.strings, greeting.values, shout(list(greeting)))
```

Template strings need the Python floor 3.14: below it a template string
is E0103, as CPython raises `SyntaxError`, and `string.templatelib` is no
module, E0206.

An escape of a surrogate code point, `\ud800` to `\udfff` or
`\U0000d800` to `\U0000dfff`, in a `str` literal or an f-string gives
that code point, as CPython keeps it (LEX-10). Such a string is written
as CPython writes it in UTF-8 mode: standard output writes U+DC80 to
U+DCFF as the bytes 0x80 to 0xFF, as `surrogateescape` does, and raises
`UnicodeEncodeError` for any other surrogate before it writes any of the
string; standard error and the report of an uncaught exception write
`\ud800`, as `backslashreplace` does.

<!-- typy-expect: accepted -->
```python
lone = "a\ud800b"
print(len(lone), repr(lone), ord(lone[1]))
try:
    print(lone)
except UnicodeEncodeError as error:
    print(error)
```

Nesting has the limits CPython has, so a program CPython refuses is
refused with E0103 and the same message: brackets nested more than 200
deep are "too many nested parentheses", and blocks nested more than 99
deep are "too many levels of indentation". Expressions and statements
nested more than 25000 deep, past any program CPython compiles, are E0103
as well (LEX-11).
