# typy-test: GEN-16
# typy-expect: accepted
# A method with type parameters may override a generic class's method that has none, in a
# class derived from a copy or in a generic class derived from it: each copy takes, for a
# call through the base, the types the base method's signature gives in that copy. A method
# held otherwise than the base's, such as `T` for `T | None`, is reached through an adapter
# each copy makes to its own base.
class Base[T]:
    def __init__(self, item: T) -> None:
        self.item = item

    def keep(self, item: T) -> T:
        print("Base keeps", item)
        return item


class Derived(Base[int]):
    def keep[U](self, item: U) -> U:
        print("Derived keeps", item)
        return item


class Again[T](Base[T]):
    def keep[U](self, item: U) -> U:
        print("Again keeps", item)
        return item


def use(base: Base[int]) -> int:
    return base.keep(5)


def use_text(base: Base[str]) -> str:
    return base.keep("t")


print(use(Base(1)), use(Derived(2)), use(Again(3)), use_text(Again("s")))
print(Derived(1).keep("d"), Again(1).keep(2.5))


class Store[T]:
    def get(self, item: T) -> T | None:
        return None


class Echo[T](Store[T]):
    def get[U](self, item: U) -> U:
        return item


def fetch(store: Store[int]) -> int | None:
    return store.get(4)


print(fetch(Store[int]()), fetch(Echo[int]()), Echo[str]().get(1.5))


class Plain[T](Store[T]):
    def get(self, item: T) -> T:
        return item


print(fetch(Plain[int]()), Plain[str]().get("p"))
