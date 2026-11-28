# typy-test: CLS-47
# typy-expect: accepted
from enum import Enum, unique


class Color(str, Enum):
    RED = "red"
    BLUE = "blue"


class Level(int, Enum):
    LOW = 1
    HIGH = 3


@unique
class Shape(Enum):
    CIRCLE = 1
    SQUARE = 2


class Code(Enum):
    OK = 200
    MISSING = 404

    @classmethod
    def _missing_(cls, value: object) -> "Code | None":
        if isinstance(value, int) and 400 <= value < 500:
            return cls.MISSING
        return None


print(str(Color.RED), repr(Color.RED), f"{Color.RED}", f"{Color.RED:>9}")
print(Color.RED == "red", Color.RED.upper(), Color("blue"), Color.RED + "!", Color.RED in {"red"})
print(str(Level.HIGH), f"{Level.HIGH:>6}", Level.LOW + 1, Level.LOW < Level.HIGH, sorted([Level.HIGH, Level.LOW]))
print(list(Shape), Code(200), Code(418), Code(404) is Code.MISSING)
try:
    Code(500)
except ValueError as error:
    print(error)
print(format(Level.HIGH), format(Color.BLUE, ">12"), format(Level.LOW, "<10") + "|")
