# typy-test: TYP-29
# typy-expect: accepted
# An overload's result that is a container is read by its class, which the
# implementation's other results do not share.
from typing import overload


@overload
def read(text: str, size: int) -> str: ...


@overload
def read(text: str, size: bytes) -> list[str]: ...


def read(text: str, size: int | bytes) -> str | list[str]:
    if isinstance(size, int):
        return text[:size]
    return text.split()


print(read("ab cd", b"x"), read("ab cd", 2))
