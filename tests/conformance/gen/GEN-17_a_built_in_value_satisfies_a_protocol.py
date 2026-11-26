# typy-test: GEN-17
# typy-expect: accepted
# A value of a built-in type satisfies a protocol whose members it has: as an argument, each
# call makes a copy for its type, and held as the protocol, beside instances of classes, a
# member is reached through the value's type.
from typing import Protocol


class HasLen(Protocol):
    def __len__(self) -> int: ...


class Upper(Protocol):
    def upper(self) -> str: ...


class Team:
    def __len__(self) -> int:
        return 11


def size(item: HasLen) -> int:
    return len(item)


sized: list[HasLen] = [[1, 2, 3], "abcd", Team(), {"a": 1}]
print([len(each) for each in sized], size("xy"), size([1]))
word: Upper = "hello"
print(word.upper())
