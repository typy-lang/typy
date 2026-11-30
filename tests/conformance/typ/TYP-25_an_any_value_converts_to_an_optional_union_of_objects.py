# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value converts to an optional union of object types, such as `str | bytes | None`:
# `None`, or the member its class says it is.
from typing import Any


def shown(value: Any) -> str:
    held: str | bytes | None = value
    if held is None:
        return "nothing"
    return repr(held)


print(shown("a"), shown(b"b"), shown(None))
