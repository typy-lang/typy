# typy-test: GEN-13
# typy-expect: rejected E0404 at 21:7
# A class that lacks a member of a generic protocol gives none of the protocol's type
# arguments, so a call that takes the protocol is refused.
from typing import Protocol


class Getter[T](Protocol):
    def get(self) -> T: ...


class Other:
    def put(self) -> int:
        return 1


def fetch[T](source: Getter[T]) -> T:
    return source.get()


print(fetch(Other()))
