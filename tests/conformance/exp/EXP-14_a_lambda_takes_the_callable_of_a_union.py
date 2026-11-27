# typy-test: EXP-14
# typy-expect: accepted
# A lambda where a union with one Callable is expected takes that Callable's types.
from collections.abc import Callable


def apply(change: str | Callable[[str], str], text: str) -> str:
    if isinstance(change, str):
        return change
    return change(text)


print(apply("fixed", "x"), apply(lambda text: text.upper() + "!", "low"))
handlers: list[int | Callable[[int], int]] = [1, lambda n: n + 1]
for handler in handlers:
    print(handler if isinstance(handler, int) else handler(10))
