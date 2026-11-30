# typy-test: GEN-14
# typy-expect: accepted
# `isinstance` with a generic class narrows a value of a base's type to some copy of the
# class: an attribute or a method not typed by a type parameter keeps its type, and one typed
# by one gives an `Any` value, each reached through the copy the object is of.
class Base:
    def show(self) -> str:
        return "base"


class Box[T](Base):
    def __init__(self, item: T, count: int) -> None:
        self.item = item
        self.count = count

    def show(self) -> str:
        return "box"

    def first(self) -> T:
        return self.item

    def bump(self, extra: int) -> int:
        self.count += extra
        return self.count

    @property
    def doubled(self) -> int:
        return self.count * 2


def describe(value: Base) -> str:
    if isinstance(value, Box):
        value.count = value.count + 1
        return value.show() + " " + str(value.count) + " " + str(value.first()) + " " + str(value.item) + " " + str(value.bump(2)) + " " + str(value.doubled)
    return value.show()


print(describe(Box(1, 2)), describe(Box("a", 3)), describe(Base()))


class Holder[T]:
    def __init__(self, detail: T) -> None:
        self.detail = detail

    def describe(self) -> str:
        return "holder " + str(self.detail)


def held(value: object) -> None:
    if isinstance(value, Holder):
        print(value.describe())


held(Holder([1, 2]))
held(Holder("text"))
