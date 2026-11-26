# typy-test: TYP-35
# typy-expect: accepted
# A protocol's method takes overloads, which a call through a protocol value, and through a
# parameter that names the protocol, reads.
from typing import Protocol, overload


class Reader(Protocol):
    @overload
    def read(self, size: int) -> str: ...

    @overload
    def read(self, size: None) -> list[str]: ...

    def read(self, size: int | None) -> str | list[str]: ...


class Text:
    def __init__(self, body: str) -> None:
        self.body = body

    def read(self, size: int | None) -> str | list[str]:
        if size is None:
            return self.body.split()
        return self.body[:size]


def first(reader: Reader) -> str:
    return reader.read(2).upper()


held: list[Reader] = [Text("ab cd"), Text("xy z")]
print(first(Text("hello there")), [each.read(None) for each in held], held[0].read(3) + "!")
