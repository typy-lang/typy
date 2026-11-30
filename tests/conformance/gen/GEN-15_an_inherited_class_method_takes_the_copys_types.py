# typy-test: GEN-15
# typy-expect: rejected E0404 at 18:19
# A class method a class inherits through `Box[int]` takes an `int` where the generic class
# names its type parameter.
class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    @classmethod
    def make(cls, item: T) -> "Box[T]":
        return cls(item)


class IntBox(Box[int]):
    pass


print(IntBox.make("text").item)
