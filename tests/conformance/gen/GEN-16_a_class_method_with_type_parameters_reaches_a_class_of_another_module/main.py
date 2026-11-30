# typy-test: GEN-16, GEN-07
# typy-expect: accepted
# A class method with type parameters called through an instance in one module reaches the
# copy of a class another module derives, which `cls` is.
from base import Maker, build


class Twice(Maker):
    @classmethod
    def make[U](cls, extra: U) -> list[U]:
        print("Twice makes", cls.__name__)
        return [extra, extra]


print(build(Maker()), build(Twice()))
