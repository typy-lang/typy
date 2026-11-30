# typy-test: GEN-16
# typy-expect: accepted
# A generic method that overrides a generic one may return a type held otherwise, such as
# `T` for `T | None`: each copy of the base's method reaches the override's copy through an
# adapter of its own.
class Base:
    def get[T](self, value: T) -> T | None:
        return None


class Derived(Base):
    def get[T](self, value: T) -> T:
        return value


def use(base: Base) -> None:
    print(base.get("a"), base.get(3), base.get(2.5))


use(Base())
use(Derived())
print(Derived().get(4) + 1)
