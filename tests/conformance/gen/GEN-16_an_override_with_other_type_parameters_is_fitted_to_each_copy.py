# typy-test: GEN-16
# typy-expect: accepted
# typy-python: 3.13
# A method that overrides a generic one may have other type parameters, or none: for each
# copy of the base's method a call needs, the override takes the types the copy's signature
# gives, or its defaults, and a call through the base runs it.
class Base:
    def pick[T](self, item: T) -> T:
        print("Base picks", item)
        return item


class Plain(Base):
    def pick(self, item: int) -> int:
        print("Plain picks", item)
        return item + 1


class More(Base):
    def pick[T, U = str](self, item: T) -> T:
        extra: list[U] = []
        print("More picks", item, len(extra))
        return item


def use(base: Base) -> int:
    return base.pick(3)


print(use(Base()), use(Plain()), use(More()))
print(Plain().pick(4), More().pick("m"))
