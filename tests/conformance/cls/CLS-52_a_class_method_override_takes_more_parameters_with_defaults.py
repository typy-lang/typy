# typy-test: CLS-52
# typy-expect: accepted
# A call through an instance of the base reaches the override, which takes its extra
# parameter's default, as datetime's `fromtimestamp` adds `tz` to date's.
class Shape:
    def __init__(self, size: int) -> None:
        self.size = size

    @classmethod
    def make(cls, size: int) -> "Shape":
        return cls(size)

    @classmethod
    def doubled(cls, size: int) -> "Shape":
        return cls.make(size * 2)


class Square(Shape):
    @classmethod
    def make(cls, size: int, border: int = 5) -> "Square":
        return cls(size + border)


class Tile(Square):
    pass


def remake(shape: Shape) -> int:
    return shape.make(3).size


print(remake(Shape(0)), remake(Square(0)), remake(Tile(0)), Square.make(1, 2).size)
print(Shape.doubled(1).size, Square.doubled(1).size, type(Tile.doubled(1)).__name__)
