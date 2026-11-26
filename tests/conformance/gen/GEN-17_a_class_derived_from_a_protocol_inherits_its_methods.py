# typy-test: GEN-17
# typy-expect: accepted
# A class may derive from a protocol: it inherits the methods with bodies of their own and
# the defaults, overrides them, and calls them through `super()`; each member whose body is
# `...` it defines itself.
from typing import Protocol


class Greeter(Protocol):
    name: str

    def greeting(self) -> str:
        return "hello " + self.name

    def shout(self) -> str:
        return self.greeting().upper()


class Plain(Greeter):
    def __init__(self, name: str) -> None:
        self.name = name


class Polite(Plain):
    def greeting(self) -> str:
        return "good day " + self.name + ", " + super().greeting()


def show(greeter: Greeter) -> str:
    return greeter.shout()


people: list[Greeter] = [Plain("ann"), Polite("bob")]
print([show(person) for person in people], Polite("cy").shout())
