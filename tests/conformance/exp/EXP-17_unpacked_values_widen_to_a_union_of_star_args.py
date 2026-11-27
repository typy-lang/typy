# typy-test: EXP-17, GEN-17
# typy-expect: accepted
# Values `*` unpacks are widened one by one to a union `*args` holds them in, and a call of
# `os.path.join` takes the parts of a path as strings, bytes or path objects.
import os
from os import path


class Place:
    def __init__(self, text: str) -> None:
        self.text = text

    def __fspath__(self) -> str:
        return self.text


def total(*values: int | str) -> str:
    return "".join(str(each) for each in values)


parts = ["srv", "data", "x.csv"]
places = [Place("a"), Place("b")]
raw = [b"x", b"y"]
numbers = [1, 2, 3]
print(path.join("/", *parts), path.join(*parts), path.join(Place("/r"), *places))
print(path.join(b"/", *raw), path.join("/", *parts, "tail"), os.fspath(Place("z")))
print(total(*numbers), total("a", *numbers), total(*["x", "y"]), total(*numbers, *parts))
