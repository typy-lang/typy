# typy-test: TYP-37
# typy-expect: rejected E0202 at 10:42
from typing import Protocol, TypeGuard


class Sized(Protocol):
    def size(self) -> int: ...


def has_size(value: object) -> TypeGuard[Sized]:
    return value is not None
