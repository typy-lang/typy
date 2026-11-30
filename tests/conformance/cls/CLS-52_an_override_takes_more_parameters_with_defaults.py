# typy-test: CLS-52
# typy-expect: accepted
# An override takes parameters after its base method's, each with a default or variadic, and a
# call through the base leaves them to their defaults.
class Shape:
    def describe(self) -> str:
        return "shape"

    def scaled(self, factor: int) -> int:
        return factor


class Square(Shape):
    def describe(self, prefix: str = "a", *, upper: bool = False) -> str:
        text = f"{prefix} square"
        return text.upper() if upper else text

    def scaled(self, factor: int, extra: int = 10, *rest: int) -> int:
        return factor * 2 + extra + sum(rest)


def tell(shape: Shape) -> str:
    return f"{shape.describe()} {shape.scaled(3)}"


shapes: list[Shape] = [Shape(), Square()]
print([tell(shape) for shape in shapes], Square().describe("the", upper=True), Square().scaled(1, 2, 3, 4))
method = shapes[1].describe
print(method(), Square().describe())
