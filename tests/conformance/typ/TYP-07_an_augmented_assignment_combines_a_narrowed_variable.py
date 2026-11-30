# typy-test: TYP-07
# typy-expect: accepted
# `x op= y` on a variable a test narrowed works on the narrowed type: a `str | None` known not
# to be None is joined, an `int | str` an isinstance test made an int is added to, and a list
# is extended in place, so another name for it sees the change.
def found(flag: int) -> str | None:
    if flag:
        return "ab"
    return None


def items(flag: int) -> list[int] | None:
    if flag:
        return [1]
    return None


def joined(flag: int) -> str:
    text = found(flag)
    if text is None:
        return "-"
    text += "c"
    text *= 2
    return text


def counted(flag: int) -> int:
    total: int | None = None
    if flag:
        total = 3
    if total is None:
        return 0
    total += 4
    total //= 2
    return total


def mixed(flag: int) -> int | str:
    value: int | str = "x"
    if flag:
        value = 2
    if isinstance(value, int):
        value += 5
    else:
        value += "y"
    return value


def shared() -> list[int]:
    first = items(1)
    other = first
    if first is not None:
        first += [7]
        first *= 2
    if other is None:
        return []
    return other


print(joined(1), joined(0), counted(1), counted(0), mixed(1), mixed(0), shared())
