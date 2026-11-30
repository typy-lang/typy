# typy-test: CLS-47
# typy-expect: rejected E0404 at 7:5
from enum import Enum


class Shade(Enum):
    _order_ = "B A"
    A = 1
    B = 2
