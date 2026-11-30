# typy-test: TYP-24
# typy-expect: accepted
# A cast of an `object` to an optional type takes `None` and a value of the type.
from typing import cast


def as_text(value: object) -> str | None:
    return cast(str | None, value)


def as_number(value: object) -> int | None:
    return cast(int | None, value)


def as_either(value: object) -> int | str | None:
    return cast(int | str | None, value)


print(as_text(None), as_text("x"), as_number(None), as_number(3))
print(as_either(None), as_either(1), as_either("a"))
