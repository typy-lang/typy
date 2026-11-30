# typy-test: EXP-14
# typy-expect: rejected E0203 at 10:14
from collections.abc import Callable


def apply(change: Callable[[str], str] | Callable[[int], int]) -> None:
    pass


apply(lambda value: value)
