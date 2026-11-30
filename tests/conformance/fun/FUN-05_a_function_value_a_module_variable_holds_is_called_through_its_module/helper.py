from collections.abc import Callable

size: Callable[[str], int] = len


def twice(value: int) -> int:
    return value * 2


scale: Callable[[int], int] = twice
