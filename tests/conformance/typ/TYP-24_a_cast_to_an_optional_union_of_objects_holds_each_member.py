# typy-test: TYP-24
# typy-expect: accepted
# A checked cast to an optional union of object types, such as `str | bytes | None`, holds
# `None`, and each member as the union holds it.
from typing import cast


def shown(value: object) -> str:
    held = cast(str | bytes | None, value)
    if held is None:
        return "nothing"
    return repr(held)


print(shown("a"), shown(b"b"), shown(None))
