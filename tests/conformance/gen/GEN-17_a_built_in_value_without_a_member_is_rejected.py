# typy-test: GEN-17
# typy-expect: rejected E0402 at 11:13
# An `int` has no `__len__`, so it does not satisfy the protocol.
from typing import Protocol


class HasLen(Protocol):
    def __len__(self) -> int: ...


x: HasLen = 5
