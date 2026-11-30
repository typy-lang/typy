# typy-test: TYP-25, CLS-39
# typy-expect: accepted
# A class held as `Any` gives the class variables, class methods and static methods it
# defines or inherits, each read from the class itself as CPython reads it, and an instance
# held as `Any` gives them too.
from typing import Any, Final


class Base:
    kind = "base"
    LIMIT: Final = 23

    @classmethod
    def make(cls) -> "Base":
        return cls()

    @staticmethod
    def twice(n: int) -> int:
        return n * 2


class Child(Base):
    kind = "child"


class Other:
    kind = "other"


def read(value: Any) -> Any:
    return value.kind


def limit(value: Any) -> Any:
    return value.LIMIT


def call(value: Any) -> Any:
    return value.twice(3)


def made(value: Any) -> str:
    return type(value.make()).__name__


values: list[Any] = [Base, Child, Other, Base(), Child(), Other()]
for value in values:
    print(read(value))
print(limit(Base), limit(Child), limit(Child()), call(Base), call(Child), call(Base()))
print(made(Base), made(Child), made(Child()))
try:
    read(int)
except AttributeError as error:
    print("AttributeError", error)
