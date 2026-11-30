# typy-test: TYP-35
# typy-expect: accepted
# Static and class methods take overloads, called through the class and through an instance.
from typing import overload


class Parser:
    @overload
    @staticmethod
    def parse(text: str) -> int: ...

    @overload
    @staticmethod
    def parse(text: bytes) -> float: ...

    @staticmethod
    def parse(text: str | bytes) -> int | float:
        if isinstance(text, str):
            return len(text)
        return len(text) / 2

    @overload
    @classmethod
    def make(cls, size: int) -> int: ...

    @overload
    @classmethod
    def make(cls, size: str) -> str: ...

    @classmethod
    def make(cls, size: int | str) -> int | str:
        return size


print(Parser.parse("abc") + 1, Parser.parse(b"abcd") * 2, Parser().parse("x"))
print(Parser.make(3) + 1, Parser.make("a").upper(), Parser().make(2))
