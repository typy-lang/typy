# typy-test: GEN-16
# typy-expect: accepted
# A generic method of a generic class may be overridden by a class derived from a copy of
# it, or by a generic class derived from it, and a method without type parameters of its
# own by one with them: a call through the base runs the object's class's copy.
class Base[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def pair[U](self, other: U) -> tuple[T, U]:
        return (self.item, other)

    def keep(self, item: T) -> T:
        return item


class Derived(Base[int]):
    def pair[U](self, other: U) -> tuple[int, U]:
        print("Derived pairs", other)
        return (self.item * 10, other)

    def keep[V](self, item: V) -> V:
        print("Derived keeps", item)
        return item


class Again[T](Base[T]):
    def pair[U](self, other: U) -> tuple[T, U]:
        print("Again pairs", other)
        return (self.item, other)


def use(base: Base[int]) -> None:
    print(base.pair("a"), base.pair(2.5), base.keep(7))


use(Base(1))
use(Derived(2))
use(Again(3))
held: Base[str] = Again("s")
print(held.pair(None), Again("t").pair(1))
