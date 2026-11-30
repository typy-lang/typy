# typy-test: CLS-47
# typy-expect: rejected E0404 at 7:5
from enum import IntEnum


class Size(IntEnum):
    SMALL = "one"
