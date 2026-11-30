# typy-test: GEN-20
# typy-expect: rejected E0201 at 8:19
from collections.abc import Callable


def wrap[**P](function: Callable[P, int]) -> Callable[P, int]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> int:
        print(len(args))
        return function(*args, **kwargs)

    return inner


def add(first: int, second: int) -> int:
    return first + second


print(wrap(add)(1, 2))
