# typy-test: EXP-11, TYP-14
# typy-expect: accepted
def pick(flag: bool) -> int | str:
    value: int | str = 1 if flag else "a"
    return value if flag else "b"


class Box[T]:
    def __init__(self, item: T, flag: bool) -> None:
        self.value: T | str = item if flag else "none"


print(pick(True), pick(False), Box(3, True).value, Box(3, False).value)
