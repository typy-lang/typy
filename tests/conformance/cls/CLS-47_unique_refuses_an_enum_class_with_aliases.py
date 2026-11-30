# typy-test: CLS-47
# typy-expect: rejected E0404 at 7:7
from enum import Enum, unique


@unique
class Shape(Enum):
    CIRCLE = 1
    ROUND = 1
    SQUARE = 2
    BOX = 2
