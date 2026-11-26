# typy-test: TYP-34
# typy-expect: accepted
# A test of `is None` whose outcome the tested value's type fixes leaves the branch it rules
# out unchecked and uncompiled, as a test of `isinstance` does; an optional value is tested
# when the program runs.
def describe(count: int, label: None) -> str:
    if count is None:
        return count.upper()
    if label is not None:
        return label.upper()
    return str(count)


def shout(text: str | None) -> str:
    if text is None:
        return "-"
    return text.upper()


print(describe(3, None), shout(None), shout("hi"))
