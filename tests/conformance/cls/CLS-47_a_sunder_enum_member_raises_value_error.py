# typy-test: CLS-47
# typy-expect: rejected E0404 at 7:5
from enum import Enum


class Shade(Enum):
    _hidden_ = 1
