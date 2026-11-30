# typy-test: TYP-14
# typy-expect: accepted
# A variable of a union that a nested function or a `lambda` captures is used member by
# member, as the variable itself is: `len`, a method, an item and an operator.
from collections.abc import Callable, Sequence


def described(data: Sequence[float], text: str | bytes) -> Callable[[], str]:
    def shown() -> str:
        return f"{len(data)} {len(text)} {text.upper()!r} {data[0]} {data[-1] * 2}"

    return shown


def counter(data: Sequence[float]) -> Callable[[], int]:
    return lambda: len(data)


items = [1.0, 2.0]
show = described(items, "ab")
print(show())
items.append(3.0)
print(show(), described((4.0,), b"xy")(), counter(items)(), counter((1.0, 2.0))())
