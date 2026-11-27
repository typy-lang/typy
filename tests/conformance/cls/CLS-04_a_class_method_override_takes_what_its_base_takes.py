# typy-test: CLS-04
# typy-expect: rejected E0404 at 14:9
class Shape:
    def __init__(self, size: int) -> None:
        self.size = size

    @classmethod
    def make(cls, size: int) -> "Shape":
        return cls(size)


class Square(Shape):
    @classmethod
    def make(cls, size: str) -> "Square":
        return cls(len(size))
