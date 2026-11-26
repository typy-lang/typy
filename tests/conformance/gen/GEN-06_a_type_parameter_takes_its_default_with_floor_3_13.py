# typy-test: GEN-06
# typy-expect: accepted
# typy-python: 3.13
# A type parameter no argument solves takes its default, which may name a parameter before
# it, and a generic class whose parameters all have defaults is named by itself.
def first[T = int](values: list[T] | None = None) -> T | None:
    if values:
        return values[0]
    return None


class Box[T = str]:
    def __init__(self, value: T | None = None) -> None:
        self.value = value

    def get(self) -> T | None:
        return self.value


def pair[A, B = A](first: A, second: B | None = None) -> tuple[A, B | None]:
    return (first, second)


box: Box = Box()
print(first([3]), first(), box.get(), Box(5).get(), pair(1), pair(1, "x"))
