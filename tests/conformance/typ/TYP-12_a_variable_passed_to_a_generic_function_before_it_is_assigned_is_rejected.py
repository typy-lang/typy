# typy-test: TYP-12
# typy-expect: rejected E0306 at 9:13
# A variable passed to a generic function before it is assigned is refused, as it is for any
# other function, since CPython raises `NameError`.
def first[T](items: list[T], default: T) -> T:
    return items[0] if items else default


print(first(later, 4))
later: list[int] = []
