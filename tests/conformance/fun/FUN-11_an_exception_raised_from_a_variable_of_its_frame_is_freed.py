# typy-test: FUN-11
# typy-expect: accepted
# An exception held in a variable of the function it leaves is not kept with its own
# traceback, so it is freed once handled, also in a program with a generator.
def joined(parts: list[str]) -> str:
    return "".join(part for part in parts)


def parse(text: str) -> int:
    invalid = ValueError(f"bad {text!r}")
    if not text.isdecimal():
        raise invalid
    return 1


try:
    print(parse("abc"))
except ValueError as error:
    print(error)
print(joined(["a", "b"]))
