# typy-test: GEN-06
# typy-expect: rejected E0404 at 12:2
# A function that takes `*args` or `**kwargs` given for a parameter specification is planned
# for TyPy 1.0.
from collections.abc import Callable


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    return function


@logged
def total(*values: int) -> int:
    return sum(values)


print(total(1, 2))
