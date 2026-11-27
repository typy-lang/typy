# typy-test: CLS-53
# typy-expect: accepted
import os
from os import path


class Place:
    def __init__(self, text: str) -> None:
        self.text = text

    def __fspath__(self) -> str:
        return self.text


class Raw:
    def __fspath__(self) -> bytes:
        return b"/dev/null"


def describe(p: os.PathLike[str]) -> str:
    return path.basename(p) + "|" + path.dirname(p) + "|" + os.fspath(p)


print(os.fspath(Place("a")), os.fspath(Raw()), os.fspath("s"), os.fspath(b"b"))
print(describe(Place("/srv/data/x.csv")), path.splitext(Place("a/b.tar.gz")), path.exists(Raw()))
print(path.join(Place("/r"), "s", Place("t")), path.relpath(Place("/a/b"), "/a"), path.isdir(Raw()))
with open(Place("/dev/null")) as text:
    print(repr(text.read()), text.name)
with open(Raw(), "rb") as data:
    print(data.read())
with open(b"/dev/null") as again:
    print(repr(again.read()))
try:
    open(Place("/typy/no/such"))
except FileNotFoundError as error:
    print("FileNotFoundError", error)
