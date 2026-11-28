# typy-test: CLS-47
# typy-expect: accepted
from enum import Enum, IntEnum


class Described(Enum):
    def label(self) -> str:
        return self.name.lower() + "!"


class Color(Described):
    RED = 1
    GREEN = 2


class Ranked(IntEnum):
    def doubled(self) -> int:
        return self.value * 2


class Size(Ranked):
    SMALL = 1
    LARGE = 5


def shown(item: Described) -> str:
    return item.label()


print(Color.RED.label(), list(Color), isinstance(Color.GREEN, Described), shown(Color.GREEN))
print(Size.LARGE.doubled(), Size.SMALL + 1, Size(5), Size.LARGE > Size.SMALL)
