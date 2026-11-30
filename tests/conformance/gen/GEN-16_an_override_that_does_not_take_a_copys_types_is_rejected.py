# typy-test: GEN-16
# typy-expect: rejected E0404 at 12:9
# A method without type parameters that overrides a generic one must take what each copy a
# call through the base needs: `Plain.pick` takes an `int`, and `use` calls `Base.pick` with
# a `str`, which CPython would pass it.
class Base:
    def pick[T](self, item: T) -> T:
        return item


class Plain(Base):
    def pick(self, item: int) -> int:
        return item + 1


def use(base: Base) -> str:
    return base.pick("a")


print(use(Plain()))
