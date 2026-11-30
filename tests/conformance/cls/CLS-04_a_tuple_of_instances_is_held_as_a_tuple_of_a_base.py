# typy-test: CLS-04
# typy-expect: accepted
# A tuple never changes, so one of a class's instances is held where one of a base's is, and
# an override may return it for its base's.
class Shape:
    def __init__(self, size: int) -> None:
        self.size = size

    def family(self) -> "tuple[Shape, ...]":
        return (self, Shape(self.size + 1))


class Square(Shape):
    def family(self) -> "tuple[Square, ...]":
        return (self, Square(self.size * 2))

    def area(self) -> int:
        return self.size * self.size


def sizes(shapes: tuple[Shape, ...]) -> list[int]:
    return [each.size for each in shapes]


def through(shape: Shape) -> list[int]:
    return sizes(shape.family())


squares = Square(3).family()
print([each.area() for each in squares], sizes(squares), through(Square(2)), through(Shape(5)))
