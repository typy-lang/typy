# typy-test: GEN-09
# typy-expect: rejected E0404 at 11:9
# A generic method that overrides one with as many type parameters must fit it, its own
# parameters named as the base's: `T` is not the `list[T]` the base method returns.
class Base:
    def wrap[T](self, item: T) -> list[T]:
        return [item]


class Plain(Base):
    def wrap[T](self, item: T) -> T:
        return item
