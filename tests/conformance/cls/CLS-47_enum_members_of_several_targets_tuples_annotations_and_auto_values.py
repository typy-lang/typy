# typy-test: CLS-47
# typy-expect: accepted
from enum import Enum, IntEnum, auto


class Shade(Enum):
    _ignore_ = ["TEMP", "SCRATCH"]
    _order_ = "DARK LIGHT MID LOW HIGH"
    TEMP = 9
    DARK: int = 1
    LIGHT = DIM = 2
    MID, LOW = 3, 4
    HIGH = auto(10)
    SCRATCH = "x"


class Level(Enum):
    FIRST = auto(5)
    SECOND = auto()
    THIRD = auto(value=20)


class Size(IntEnum):
    SMALL = "1"
    LARGE = " 2_0 "


print(list(Shade), Shade.DIM, Shade.DIM is Shade.LIGHT, Shade.HIGH.value)
print([(member.name, member.value) for member in Level])
print(Size.SMALL + Size.LARGE, Size.LARGE.value, Size(20))
print(len(Shade), Shade["DIM"], Shade(3))
