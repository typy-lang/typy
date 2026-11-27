# typy-test: CLS-52
# typy-expect: rejected E0404 at 12:9
# A call through the base could not give a parameter the override adds without a default.


class Shape:
    def describe(self) -> str:
        return "shape"


class Square(Shape):
    def describe(self, prefix: str) -> str:
        return prefix
