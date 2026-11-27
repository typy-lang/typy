# typy-test: TYP-07
# typy-expect: accepted
# `x op= y` on a variable a test narrowed to an instance calls the class's operator method and
# assigns its result, as CPython does.
class Count:
    def __init__(self, value: int) -> None:
        self.value = value

    def __add__(self, other: "Count") -> "Count":
        return Count(self.value + other.value)


def total(start: Count | None) -> int:
    if start is not None:
        start += Count(2)
        return start.value
    return 0


print(total(Count(1)), total(None))
