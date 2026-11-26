# typy-test: GEN-16
# typy-expect: accepted
# A class method with type parameters may be called through an instance: the call runs the
# copy for its arguments of the object's own class, which `cls` is, also when a class
# derived from the instance's static class defines the method again.
class R:
    @classmethod
    def make[U](cls, extra: U) -> list[U]:
        print("R makes", cls.__name__)
        return [extra]


def build(item: R) -> None:
    print(item.make(1), item.make("a"))


class S(R):
    pass


class T(S):
    @classmethod
    def make[U](cls, extra: U) -> list[U]:
        print("T makes", cls.__name__)
        return [extra, extra]


build(R())
build(S())
build(T())
items: list[R] = [S(), T()]
for each in items:
    print(each.make(2.5))
print(T().make(None), R.make(0))


def build_with[V](item: R, value: V) -> list[V]:
    return item.make(value)


print(build_with(T(), "v"), build_with(R(), 3))
