# typy-test: GEN-16
# typy-expect: accepted
# A method with type parameters may override one without: a call through the base runs the
# override's copy for the types the base's signature gives, and a call through the class
# itself solves them from its arguments. One held otherwise than the base's, such as `T` for
# `int | None`, is reached through an adapter.
class Base:
    def get(self, value: int) -> int:
        return value


class Derived(Base):
    def get[T](self, value: T) -> T:
        print("Derived gets", value)
        return value


class Listed(Base):
    def get[T](self, value: T) -> T:
        items: list[T] = [value, value]
        return items[0]


def use(base: Base) -> int:
    return base.get(5)


print(use(Base()), use(Derived()), Derived().get("a"), Derived().get(2.5))
print(use(Listed()), Listed().get("b"), Listed().get([1]))


class Finder:
    def find(self, value: int) -> int | None:
        return None


class Exact(Finder):
    def find[T](self, value: T) -> T:
        return value


def look(finder: Finder) -> int | None:
    return finder.find(7)


print(look(Finder()), look(Exact()), Exact().find("e"))
