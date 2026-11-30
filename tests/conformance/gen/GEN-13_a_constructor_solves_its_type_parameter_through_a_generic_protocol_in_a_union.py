# typy-test: GEN-13
# typy-expect: accepted
from typing import Protocol


class Getter[T](Protocol):
    def get(self) -> T: ...


class Counter:
    def get(self) -> int:
        return 3


class Namer:
    def get(self) -> str:
        return "name"


class Holder[T]:
    def __init__(self, source: Getter[T] | str) -> None:
        self.value: T | str = source if isinstance(source, str) else source.get()

    def show(self) -> str:
        return f"{type(self).__name__} holds {self.value!r}"


print(Holder(Counter()).show(), Holder(Namer()).show())
print(Holder[int]("text").show())
