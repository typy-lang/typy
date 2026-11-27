# typy-test: CLS-04
# typy-expect: rejected E0404 at 18:6
# A list may change, so one of a class's instances is not one of a base's instances: a
# shape the function adds would not be a square.
class Shape:
    pass


class Square(Shape):
    pass


def grow(shapes: list[Shape]) -> None:
    shapes.append(Shape())


squares = [Square()]
grow(squares)
