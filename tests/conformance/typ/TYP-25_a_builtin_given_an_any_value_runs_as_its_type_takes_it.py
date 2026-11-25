# typy-test: TYP-25
# typy-expect: accepted
# `abs`, `int`, `float`, `round`, `divmod`, `chr`, `ord`, `hex`, `oct`, `bin`, `range` and
# `format` given an `Any` value run as the value's type takes them, a `bool` as the `int`
# it is, and any other type raises the `TypeError` CPython raises for the builtin.
from typing import Any


def show(name: str, value: Any) -> None:
    try:
        if name == "abs":
            print(abs(value))
        elif name == "int":
            print(int(value))
        elif name == "float":
            print(float(value))
        elif name == "round":
            print(round(value), round(value, 1))
        elif name == "divmod":
            print(divmod(value, 3), divmod(7, value))
        elif name == "chr":
            print(chr(value))
        elif name == "ord":
            print(ord(value))
        elif name == "hex":
            print(hex(value), oct(value), bin(value))
        elif name == "range":
            print(list(range(value)))
        else:
            print(format(value, ">6"))
    except (TypeError, ValueError) as error:
        print(name, type(error).__name__, error)


samples: list[Any] = [-7, 2.75, True, "12", None, [1]]
for builtin in ["abs", "int", "float", "round", "divmod", "chr", "ord", "hex", "range", "format"]:
    for sample in samples:
        show(builtin, sample)
