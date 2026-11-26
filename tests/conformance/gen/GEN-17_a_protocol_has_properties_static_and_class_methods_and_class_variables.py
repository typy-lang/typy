# typy-test: GEN-17
# typy-expect: accepted
# A protocol may have properties, with setters, static methods, class methods, class
# variables and defaults: an attribute or a property of a class satisfies a property, and a
# member of each other kind one of its own kind; each is reached through the object's class.
from typing import ClassVar, Protocol


class Gauge(Protocol):
    scale: ClassVar[float]

    @property
    def level(self) -> int: ...

    @level.setter
    def level(self, value: int) -> None: ...

    @staticmethod
    def describe(prefix: str, count: int = 1) -> str: ...


class Tank:
    scale: ClassVar[float] = 2.5

    def __init__(self) -> None:
        self.level = 1

    @staticmethod
    def describe(prefix: str, count: int = 1) -> str:
        return prefix + " tank" * count


class Meter:
    scale: ClassVar[float] = 0.5

    def __init__(self) -> None:
        self.raw = 10

    @property
    def level(self) -> int:
        return self.raw // 2

    @level.setter
    def level(self, value: int) -> None:
        self.raw = value * 2

    @staticmethod
    def describe(prefix: str, count: int = 1) -> str:
        return prefix + " meter"


class Big(Tank):
    scale: ClassVar[float] = 9.0


gauges: list[Gauge] = [Tank(), Meter(), Big()]
for gauge in gauges:
    gauge.level = gauge.level + 3
    gauge.level += 1
    print(gauge.level, gauge.scale, gauge.describe("a"), gauge.describe("b", count=2))


class Measured(Protocol):
    unit: ClassVar[str]
    limit: int = 10

    @property
    def size(self) -> int: ...

    @staticmethod
    def kind() -> str: ...

    @classmethod
    def make(cls, size: int) -> "Measured": ...


class Box:
    unit: ClassVar[str] = "cm"

    def __init__(self, size: int) -> None:
        self.size = size
        self.limit = 3

    @staticmethod
    def kind() -> str:
        return "box"

    @classmethod
    def make(cls, size: int) -> "Box":
        return cls(size)


class Bag:
    unit: ClassVar[str] = "l"

    def __init__(self, held: int) -> None:
        self.held = held
        self.limit = 7

    @property
    def size(self) -> int:
        return self.held * 2

    @staticmethod
    def kind() -> str:
        return "bag"

    @classmethod
    def make(cls, size: int) -> "Bag":
        return cls(size // 2)


things: list[Measured] = [Box(3), Bag(4)]
for thing in things:
    print(thing.size, thing.kind(), thing.make(8).size, thing.unit, thing.limit)
