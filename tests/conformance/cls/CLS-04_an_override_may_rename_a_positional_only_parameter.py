# typy-test: CLS-04
# typy-expect: accepted
# No call names a parameter the base method takes by position only, so an override may name
# it as it likes, and may take it by keyword too.
class Shape:
    def scaled(self, factor: float, /) -> float:
        return factor


class Square(Shape):
    def scaled(self, by: float, /) -> float:
        return by * 2


class Named(Shape):
    def scaled(self, amount: float) -> float:
        return amount * 3


shapes: list[Shape] = [Shape(), Square(), Named()]
print([shape.scaled(2.0) for shape in shapes], Named().scaled(amount=1.0))
