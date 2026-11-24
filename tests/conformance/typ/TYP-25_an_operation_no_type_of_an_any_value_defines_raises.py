# typy-test: TYP-25
# typy-expect: accepted
# An operation the type of an `Any` value does not define raises the `AttributeError` or
# `TypeError` CPython raises, with its text.
from typing import Any


def failures(seven: Any, text: Any, nothing: Any) -> None:
    attempts = ["method", "attribute", "concatenate", "unsupported", "unary", "ordering"]
    for attempt in attempts:
        try:
            if attempt == "method":
                print(seven.upper())
            elif attempt == "attribute":
                print(nothing.size)
            elif attempt == "concatenate":
                print(text + 1)
            elif attempt == "unsupported":
                print(seven - text)
            elif attempt == "unary":
                print(-text)
            else:
                print(seven < text)
        except (TypeError, AttributeError) as error:
            print(type(error).__name__, error)


failures(7, "s", None)
